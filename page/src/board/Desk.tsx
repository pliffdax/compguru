import {
  memo,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { flushSync } from "react-dom";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { Name as Sign } from "../lib/Sign";
import {
  add,
  again,
  chainOf,
  connect,
  endOf,
  flip,
  move,
  nameHere,
  outline,
  path,
  taken,
} from "./doc";
import { cell, Figure, legLines, stroke } from "./Figure";
import { levels, type Run } from "./run";
import {
  arrows,
  choice,
  count,
  from,
  id,
  joints,
  legsOf,
  nothing,
  plus,
  same,
  to,
  type Board,
  type Choice,
  type Name,
  type Parts,
  type Point,
} from "./sheet";
import { clear, left, look, type View } from "./sight";
import { texts } from "./words";

/**
 * What the next click puts on the sheet. It stays in the hand after the first
 * time (`more`): a name for another leg or line, an element for a free place.
 * Any other click is as usual then and ends it.
 */
export type Tool =
  { as: "part"; key: string; more?: boolean } | { as: "name"; more?: boolean };

/** From cells of the sheet to pixels from its corner, and the zoom. */
export type Place = (at: Point) => { x: number; y: number; zoom: number };

/** So much of the sheet is under the bar of what is chosen. */
export const barRoom = 60;
const least = 0.04;
const greatest = 4;

type Hit =
  | { as: "end"; at: Point; leg?: [element: number, leg: number] }
  | { as: "element"; i: number }
  | { as: "wire"; i: number; at: Point }
  | null;
type Drag =
  | { as: "pan"; x: number; y: number; view: View }
  | { as: "move"; start: Point; by: Point; what: Choice; only: Choice }
  | { as: "wire"; from: Point; to: Point; pressed: boolean }
  | { as: "box"; from: Point; to: Point; with: Choice };

const round = ([x, y]: Point): Point => [Math.round(x), Math.round(y)];

export function Desk({
  svg,
  circuit,
  board,
  parts,
  run,
  titleOf,
  tool,
  onTool,
  chosen,
  onChoose,
  keyed,
  onKeyed,
  onChange,
  onPress,
  onRename,
  onInside,
  children,
}: {
  svg: RefObject<SVGSVGElement | null>;
  /** By this name the sheet knows where the person has left it. */
  circuit: string;
  board: Board;
  parts: Parts;
  run: Run | null;
  titleOf: (key: string) => string;
  tool: Tool | null;
  onTool: (tool: Tool | null) => void;
  chosen: Choice;
  onChoose: (chosen: Choice) => void;
  /** The person goes over the sheet with the keyboard and not with a mouse. */
  keyed: boolean;
  onKeyed: (keyed: boolean) => void;
  onChange: (next: Board, chosen: Choice) => void;
  onPress: (signal: string) => void;
  /** The person wants to type the name that is chosen. */
  onRename: () => void;
  /** The person wants to see what an element has inside. */
  onInside: (element: number) => void;
  /**
   * The bar and the card of what is chosen. They stand over the sheet, and
   * here they have taken their places before it looks what they hide. A name
   * is written at its own point: `place` tells where that is on the screen.
   */
  children?: (place: Place) => ReactNode;
}) {
  const { t } = useSpeech();
  const cells = useId();
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Point>([0, 0]);
  const [view, setView] = useState<View>(
    () => left.get(circuit) ?? { x: 0, y: 0, zoom: 1 },
  );
  const [drag, setDrag] = useState<Drag | null>(null);
  /** The cell under the pointer, for the outline of a new element. */
  const [pointer, setPointer] = useState<Point | null>(null);
  /** Whether the person has found out that the inputs can be pressed. */
  const [pressed, setPressed] = useState(board.presses.length > 0);
  const [hover, setHover] = useState<Point | null>(null);

  // View -------------------------------------------------------------------
  useLayoutEffect(() => {
    const node = box.current;
    if (!node) return;
    const watch = new ResizeObserver(([e]) =>
      setSize([e.contentRect.width, e.contentRect.height]),
    );
    watch.observe(node);
    return () => watch.disconnect();
  }, []);
  /** The person has moved or enlarged the sheet and wants it so. */
  const [own, setOwn] = useState(() => left.has(circuit));
  /** Their zoom, since the drawing was fitted into less room by itself. */
  const [wanted, setWanted] = useState<number | null>(null);
  const barred = count(chosen) > 0;
  const fit = useCallback(
    (most = 1.75) => {
      const all = outline(board, parts);
      if (!all || !size[0]) return;
      const [w, h] = [all[2] - all[0], all[3] - all[1]].map((n) => n * cell);
      // The bar at the bottom has its own place under the drawing.
      const low = size[1] - (size[1] > 300 || barred ? barRoom : 16);
      // So have the buttons in the corner: it stands under them or beside them.
      const [under, beside] = [
        [16, 56, size[0] - 16, low],
        [16, 16, size[0] - 122, low],
      ].map(([a, b, c, d]) => ({
        zoom: Math.min(most, (c - a) / w, (d - b) / h),
        middle: [(a + c) / 2, (b + d) / 2],
      }));
      const room = beside.zoom > under.zoom ? beside : under;
      const zoom = Math.max(least, room.zoom);
      const start = (i: 0 | 1) =>
        room.middle[i] - ((all[i] + all[i + 2]) / 2) * cell * zoom;
      setView({ x: start(0), y: start(1), zoom });
    },
    [board, parts, size, barred],
  );
  // A drawing opens as a whole, once it is known how large it is. It stays
  // so in a window of another size until the person goes to a part of it.
  const [fitted, setFitted] = useState<Point | null>(own ? null : [-1, -1]);
  useEffect(() => {
    if (own) left.set(circuit, view);
    else left.delete(circuit);
  }, [circuit, own, view]);
  const known = board.elements.every((e) => parts.has(e.part));
  // The same goes for a drawing that comes to an empty sheet at once, for a
  // copy that is put out of sight, for what is chosen when the sheet gets
  // lower, and for a drawing that a panel would cover.
  // Whoever gives names has the next leg in sight, so the sheet stays then. The
  // diagram, which opens with the first one, still finds room.
  const [naming, setNaming] = useState(false);
  const now = {
    count: board.elements.length,
    names: board.names.length,
    size,
  };
  const [before, setBefore] = useState(now);
  if (
    before.count !== now.count ||
    before.names !== now.names ||
    !same(before.size, size)
  ) {
    setBefore(now);
    const more = now.count > before.count;
    const named = now.names > before.names;
    const first = more && !before.count && now.count > 1;
    const inside = (box: number[], sheet: Point) =>
      box.every((n, i) => {
        const at = view[i % 2 ? "y" : "x"] + n * cell * view.zoom;
        return i < 2 ? at >= 0 : at <= sheet[i - 2];
      });
    // The bar of what is chosen would hide it as well.
    const free: Point = [size[0], size[1] - barRoom];
    const out = board.elements.some(({ at: [x, y], part }, i) => {
      const [w, h] = parts.get(part)?.shape.size ?? [4, 4];
      return chosen.elements.has(i) && !inside([x, y, x + w, y + h], free);
    });
    // A new name only makes the panel below a row higher.
    const panel = size.some((n, k) => Math.abs(n - before.size[k]) > 99);
    const all = more ? null : outline(board, parts);
    const seen = all && ((panel && !own) || inside(all, before.size));
    const cut = seen && !inside(all, size);
    if (first) setOwn(false);
    const opens = panel && naming && !own;
    if (first || cut || opens || (out && (more || size[1] < before.size[1])))
      setFitted([-1, -1]);
    else if (more || named) setFitted(null);
    if (more || named) setNaming(named && !more && (naming || fitted !== null));
  }
  if (fitted && size[0] > 0 && known && !same(fitted, size)) {
    setFitted(size);
    // What the person has made smaller stays so.
    const most = own ? (wanted ?? view.zoom) : undefined;
    if (most) setWanted(most);
    fit(most);
  }
  // How large the bar and the card are is known only when they are there. An
  // element that the keyboard has brought is moved clear of them, and one that
  // was in sight stays so in a sheet of another size. Where the person puts the
  // sheet or an element by hand, there it stays, and so does their zoom.
  const last = useRef({ size, count: 0, seen: false, at: "" });
  useLayoutEffect(() => {
    const { size: before, count, seen, at: old } = last.current;
    const [i] = chosen.elements;
    const at = i === undefined ? "" : `${i} ${board.elements[i]?.at}`;
    // By the keyboard, which does not see what it goes under.
    const moved = old.split(" ")[0] === `${i}` && old !== at;
    const brought = keyed && (board.elements.length > count || moved);
    const resized = !same(before, size);
    const now =
      box.current && chosen.elements.size === 1
        ? look(box.current, brought)
        : null;
    last.current = {
      size,
      at,
      count: board.elements.length,
      seen: brought || (resized ? seen : !now?.hidden),
    };
    if (now?.hidden && (brought || (resized && seen)))
      setView((v) => clear(now, own && !brought ? 1 : 0.5, v));
  }, [size, view, own, keyed, chosen, board.elements]);
  const takeOver = useCallback(() => {
    setFitted(null);
    setOwn(true);
    setWanted(null);
  }, []);
  const zoomAt = useCallback(
    (by: number, x: number, y: number) => {
      takeOver();
      setView((v) => {
        const zoom = Math.min(greatest, Math.max(least, v.zoom * by));
        const k = zoom / v.zoom;
        return { x: x - (x - v.x) * k, y: y - (y - v.y) * k, zoom };
      });
    },
    [takeOver],
  );
  useEffect(() => {
    const node = box.current;
    if (!node) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const at = node.getBoundingClientRect();
      const line = e.deltaMode ? 16 : 1;
      const [dx, dy] = [e.deltaX * line, e.deltaY * line];
      if (e.ctrlKey || e.metaKey)
        zoomAt(
          Math.exp(-Math.max(-60, Math.min(60, dy)) / 90),
          e.clientX - at.x,
          e.clientY - at.y,
        );
      else {
        const side = e.shiftKey && !dx;
        takeOver();
        setView((v) => ({
          ...v,
          x: v.x - (side ? dy : dx),
          y: v.y - (side ? 0 : dy),
        }));
      }
    };
    // WebKit has its own events for two fingers on a trackpad.
    let last = 1;
    const pinch = (e: Event) => {
      e.preventDefault();
      const { scale, clientX, clientY } = e as Event & {
        scale: number;
        clientX: number;
        clientY: number;
      };
      const at = node.getBoundingClientRect();
      if (e.type === "gesturechange")
        zoomAt(scale / last, clientX - at.x, clientY - at.y);
      last = e.type === "gesturestart" ? 1 : scale;
    };
    const own = ["gesturestart", "gesturechange"];
    node.addEventListener("wheel", wheel, { passive: false });
    for (const name of own) node.addEventListener(name, pinch);
    return () => {
      node.removeEventListener("wheel", wheel);
      for (const name of own) node.removeEventListener(name, pinch);
    };
  }, [takeOver, zoomAt]);

  // Places -----------------------------------------------------------------
  const legs = useMemo(() => legsOf(board, parts), [board, parts]);
  /** Where a line may begin: legs, names and ends that lead nowhere. */
  const ends = useMemo(() => {
    const found = new Map<string, Hit & { as: "end" }>();
    const times = new Map<string, number>();
    for (const w of board.wires)
      for (const p of [from(w), to(w)])
        times.set(id(p), (times.get(id(p)) ?? 0) + 1);
    for (const w of board.wires)
      for (const at of [from(w), to(w)])
        if (times.get(id(at)) === 1) found.set(id(at), { as: "end", at });
    for (const { at } of board.names) found.set(id(at), { as: "end", at });
    legs.forEach((all, i) =>
      all.forEach((at, k) => found.set(id(at), { as: "end", at, leg: [i, k] })),
    );
    return found;
  }, [board, legs]);
  const place = (e: { clientX: number; clientY: number }): Point => {
    const at = svg.current?.getBoundingClientRect() ?? new DOMRect();
    return [
      (e.clientX - at.x - view.x) / view.zoom / cell,
      (e.clientY - at.y - view.y) / view.zoom / cell,
    ];
  };
  const hit = ([x, y]: Point): Hit => {
    // A finger or a mouse is as wide as ever when the drawing is small.
    const near = Math.min(1.2, Math.max(0.6, 7 / view.zoom / cell));
    let best: Hit = null;
    let far = near;
    const [cx, cy] = round([x, y]);
    for (let dx = -1; dx <= 1; dx++)
      for (let dy = -1; dy <= 1; dy++) {
        const end = ends.get(id([cx + dx, cy + dy]));
        const d = Math.hypot(cx + dx - x, cy + dy - y);
        if (end && d < far) [best, far] = [end, d];
      }
    if (best) return best;
    for (let i = board.elements.length - 1; i >= 0; i--) {
      const { at, part } = board.elements[i];
      const [w, h] = parts.get(part)?.shape.size ?? [4, 4];
      if (x < at[0] - 1 || x > at[0] + w + 1) continue;
      if (y < at[1] || y > at[1] + h) continue;
      if (x >= at[0] && x <= at[0] + w) return { as: "element", i };
      const leg = legs[i].findIndex(
        (p) => Math.abs(p[1] - y) < 0.45 && Math.abs(p[0] - x) <= 1,
      );
      if (leg >= 0) return { as: "end", at: legs[i][leg], leg: [i, leg] };
    }
    far = near * 0.8;
    board.wires.forEach(([a, b, c, d], i) => {
      const long = (c - a) ** 2 + (d - b) ** 2 || 1;
      const k = Math.max(0, Math.min(1, ((x - a) * (c - a) + (y - b) * (d - b)) / long)); // prettier-ignore
      const at: Point = [a + k * (c - a), b + k * (d - b)];
      const off = Math.hypot(at[0] - x, at[1] - y);
      if (off < far) {
        far = off;
        best = { as: "wire", i, at: round(at) };
      }
    });
    return best;
  };
  /** Where a line that ends at the pointer would end. */
  const target = (p: Point): Point => {
    const found = hit(p);
    return found?.as === "end" || found?.as === "wire" ? found.at : round(p);
  };

  /** The leg or the line that a click is meant for, if it went a bit aside. */
  const aim = (p: Point): Point | null => {
    const found = hit(p);
    if (found && found.as !== "element") return found.at;
    let best: Point | null = null;
    let far = 1.5;
    for (const at of legs.flat()) {
      const d = Math.hypot(at[0] - p[0], at[1] - p[1]);
      if (d < far) [best, far] = [at, d];
    }
    return best ?? (found ? null : round(p));
  };
  /** The input whose digit is at the pointer, or so near that it is meant. */
  const digitAt = (e: PointerEvent): string | null => {
    const over = (e.target as Element).closest("[data-signal], [data-name]");
    if (over || hit(place(e))) return over?.getAttribute("data-signal") ?? null;
    let best: string | null = null;
    let far = 9;
    for (const d of svg.current?.querySelectorAll("[data-signal]") ?? []) {
      const { left, right, top, bottom } = d.getBoundingClientRect();
      const off = Math.hypot(
        Math.max(left - e.clientX, 0, e.clientX - right),
        Math.max(top - e.clientY, 0, e.clientY - bottom),
      );
      if (off < far) [best, far] = [d.getAttribute("data-signal"), off];
    }
    return best;
  };

  // Pointer ----------------------------------------------------------------
  /** Names go on while the person clicks legs and lines. */
  const goesOn = tool?.as === "name" && tool.more === true;
  const taking = goesOn ? null : tool;
  const nameAt = (at: Point) => {
    const named = nameHere(board, parts, at);
    onChange(named.board, choice({ names: [named.name] }));
    onTool({ as: "name", more: true });
    onRename();
  };
  const shape = tool?.as === "part" ? parts.get(tool.key)?.shape : undefined;
  const corner = ([x, y]: Point): Point => {
    const [w, h] = shape?.size ?? [4, 4];
    return round([x - w / 2, y - h / 2]);
  };
  const putAt = (p: Point, more: boolean) => {
    if (tool?.as !== "part" || !shape) return;
    const at = corner(p);
    if (taken(board, parts, shape.size, at)) return;
    const next = add(board, parts, tool.key, at);
    onChange(next.board, next.chosen);
    onTool(more ? { ...tool, more } : null);
    setPointer(null);
  };
  const finish = (a: Point, b: Point) => {
    setDrag(null);
    if (!same(a, b)) onChange(connect(board, parts, a, b), nothing);
  };
  /** A press comes after what was typed in the bar. */
  const leave = () =>
    flushSync(() => svg.current?.focus({ preventScroll: true }));
  /** Where the mouse was. The sheet may go along under one that stands still. */
  const mouse = useRef<Point | null>(null);
  const down = (e: PointerEvent<SVGSVGElement>) => {
    onKeyed(false);
    const p = place(e);
    const hold = () => e.currentTarget.setPointerCapture(e.pointerId);
    if (e.button === 1) {
      e.preventDefault();
      setDrag({ as: "pan", x: e.clientX, y: e.clientY, view });
      takeOver();
      hold();
      return;
    }
    if (e.button !== 0) return;
    if (taking?.as === "part") {
      if (!taking.more || !(hit(p) || digitAt(e))) {
        putAt(p, true);
        return;
      }
      onTool(null);
    } else if (taking) {
      const at = aim(p);
      if (at) nameAt(at);
      return;
    }
    if (drag?.as === "wire") {
      finish(drag.from, target(p));
      return;
    }
    const over = e.target as Element;
    const signal = digitAt(e);
    if (signal) {
      if (goesOn) onTool(null);
      setPressed(true);
      onPress(signal);
      return;
    }
    const tag = over.closest("[data-name]")?.getAttribute("data-name");
    const found = tag ? null : hit(p);
    if (goesOn && found?.as !== "end" && found?.as !== "wire") onTool(null);
    hold();
    if (found?.as === "end") {
      if (count(chosen)) onChoose(nothing);
      setDrag({ as: "wire", from: found.at, to: found.at, pressed: true });
      return;
    }
    const only = tag ? choice({ names: [Number(tag)] }) : onlyIt(found);
    if (!only) {
      setDrag({
        as: "box",
        from: p,
        to: p,
        with: e.shiftKey ? chosen : nothing,
      });
      if (!e.shiftKey) onChoose(nothing);
      return;
    }
    const inside = contains(chosen, only);
    if (e.shiftKey) {
      onChoose(inside ? less(chosen, only) : both(chosen, whole(only)));
      return;
    }
    if (!inside) onChoose(whole(only));
    const alone = !inside || (chosen.wires.size && !chosen.elements.size);
    setDrag({
      as: "move",
      start: p,
      by: [0, 0],
      what: alone ? only : chosen,
      only,
    });
  };
  const onlyIt = (found: Hit): Choice | null =>
    found?.as === "element"
      ? choice({ elements: [found.i] })
      : found?.as === "wire"
        ? choice({ wires: [found.i] })
        : null;
  /** A click on a line means all of it up to the next branches. */
  const whole = (c: Choice): Choice =>
    c.wires.size
      ? choice({ wires: chainOf(board, parts, [...c.wires][0]) })
      : c;
  const slide = (e: PointerEvent<SVGSVGElement>) => {
    const p = place(e);
    const now: Point = [e.clientX, e.clientY];
    if (keyed && mouse.current && same(mouse.current, now)) return;
    mouse.current = now;
    onKeyed(false);
    if (taking) {
      const usual = taking.as === "part" && taking.more && hit(p);
      const now = usual ? null : taking.as === "part" ? corner(p) : aim(p);
      if (!pointer || !now || !same(pointer, now)) setPointer(now);
      return;
    }
    if (!drag) {
      const found = hit(p);
      const at = found?.as === "end" ? found.at : null;
      if (at ? !hover || !same(at, hover) : hover) setHover(at);
      return;
    }
    if (drag.as === "pan") {
      const { x, y, view } = drag;
      setView({
        ...view,
        x: view.x + e.clientX - x,
        y: view.y + e.clientY - y,
      });
    } else if (drag.as === "box") setDrag({ ...drag, to: p });
    else if (drag.as === "wire") {
      const to = target(p);
      if (!same(to, drag.to)) draw({ ...drag, to });
    } else {
      const by = round([p[0] - drag.start[0], p[1] - drag.start[1]]);
      if (!same(by, drag.by)) draw({ ...drag, by });
    }
  };
  /** A person who draws finds everything where it was. */
  const draw = (next: Drag) => {
    setFitted(null);
    setDrag(next);
  };
  const up = (e: PointerEvent<SVGSVGElement>) => {
    // An element that was dragged here from the list.
    if (tool?.as === "part" && dragged.current) {
      putAt(place(e), e.shiftKey);
      return;
    }
    if (!drag) return;
    const p = place(e);
    if (drag.as === "wire") {
      if (!drag.pressed) return;
      // A click without a move leaves the line at the pointer.
      if (!same(drag.from, target(p))) finish(drag.from, target(p));
      else if (goesOn) {
        setDrag(null);
        nameAt(drag.from);
      } else setDrag({ ...drag, pressed: false });
      return;
    }
    setDrag(null);
    if (drag.as === "box") onChoose(both(drag.with, inBox({ ...drag, to: p })));
    if (drag.as !== "move") return;
    const by = round([p[0] - drag.start[0], p[1] - drag.start[1]]);
    if (same(by, [0, 0])) {
      if (goesOn && drag.only.wires.size) nameAt(target(p));
      else onChoose(whole(drag.only));
      return;
    }
    const next = move(board, parts, drag.what, by);
    onChange(next, again(board, next, drag.what, by));
  };
  const inBox = ({ from: a, to: b }: Drag & { as: "box" }): Choice => {
    const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])];
    const [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
    const has = ([x, y]: Point) => x >= x0 && x <= x1 && y >= y0 && y <= y1;
    const pick = <T,>(all: T[], ok: (v: T) => boolean) =>
      all.flatMap((v, i) => (ok(v) ? [i] : []));
    return choice({
      elements: pick(board.elements, ({ at, part }) => {
        const [w, h] = parts.get(part)?.shape.size ?? [4, 4];
        return at[0] < x1 && at[0] + w > x0 && at[1] < y1 && at[1] + h > y0;
      }),
      wires: pick(board.wires, (w) => has(from(w)) && has(to(w))),
      names: pick(board.names, (n) => has(n.at)),
    });
  };
  const twice = (e: MouseEvent) => {
    if (tool && !goesOn) return;
    // The sheet has the pointer since the press, so it is the target.
    const over = document.elementFromPoint(e.clientX, e.clientY);
    if (over?.closest("[data-name]")) {
      onRename();
      return;
    }
    const found = hit(place(e));
    if (found?.as === "element") {
      onInside(found.i);
      return;
    }
    if (found?.as !== "end" || !found.leg) return;
    setDrag(null);
    if (tool) onTool(null);
    const [i, k] = found.leg;
    onChange(flip(board, i, k + 1), choice({ elements: [i] }));
  };
  // The list of elements begins such a drag outside of the sheet.
  const dragged = useRef(false);
  useEffect(() => {
    const start = (e: globalThis.PointerEvent) => {
      dragged.current = Boolean(
        (e.target as Element | null)?.closest("[data-draggable]"),
      );
    };
    window.addEventListener("pointerdown", start, true);
    return () => window.removeEventListener("pointerdown", start, true);
  }, []);

  // Keyboard ---------------------------------------------------------------
  /** Where the arrows have come. */
  const [cursor, setCursor] = useState<Point | null>(null);
  /** The first leg without a line and a name. */
  const open = useMemo(() => {
    const lines = board.wires.flatMap((w) => [from(w), to(w)]);
    const used = new Set([...lines, ...board.names.map((n) => n.at)].map(id));
    return legs.flat().find((p) => !used.has(id(p)));
  }, [board, legs]);
  /** An empty sheet has no place to begin. */
  const first = open ?? [...ends.values()].at(0)?.at ?? null;
  /** What is chosen or in the hand has the keys for itself. */
  const free = !count(chosen) && tool?.as !== "part";
  const here = first && free ? (cursor ?? first) : null;
  // They go on from what was chosen last, and names from leg to leg.
  const [was, setWas] = useState({ chosen, tool });
  if (was.chosen !== chosen || was.tool !== tool) {
    setWas({ chosen, tool });
    const unnamed = tool?.as === "name" ? open : undefined;
    const next = unnamed ?? endOf(board, parts, was.chosen);
    if (next && !count(chosen)) setCursor(next);
  }
  const spot = keyed ? here : null;
  /** The sheet goes along when something leaves the part of it that is seen. */
  const follow = ([x0, y0, x1, y1]: number[]) => {
    const [dx, dy] = [
      [x0, x1],
      [y0, y1],
    ].map((ends, k) => {
      const [a, b] = ends.map(
        (v) => view[k ? "y" : "x"] + v * cell * view.zoom,
      );
      const back = Math.min(0, size[k] - (k ? 60 : 14) - b);
      return a + back < 14 ? 14 - a : back;
    });
    if (!dx && !dy) return;
    setFitted(null);
    setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
  };
  const [seen, setSeen] = useState(spot);
  if (spot && !(seen && same(seen, spot))) {
    setSeen(spot);
    follow([...spot, ...spot]);
  }
  // A name that has just been typed is seen, and so is what the arrows move.
  const [earlier, setEarlier] = useState(board);
  if (earlier !== board) {
    setEarlier(board);
    const old = earlier.elements;
    const elements = board.elements.filter(
      ({ at }, i) =>
        keyed && chosen.elements.has(i) && old[i] && !same(old[i].at, at),
    );
    const names = board.names.filter(
      ({ name, at }) =>
        board.elements === old &&
        !earlier.names.some((n) => n.name === name && same(n.at, at)),
    );
    const box =
      (elements.length || names.length === 1) &&
      outline({ ...board, elements, wires: [], names }, parts);
    if (box) follow(box);
  }
  /** Enter does at the cursor what a click does at the pointer. */
  const enter = (p: Point) => {
    setCursor(p);
    const found = hit(p);
    if (drag?.as === "wire") finish(drag.from, p);
    else if (tool) {
      const at = aim(p);
      if (at) nameAt(at);
    } else if (found?.as === "end")
      setDrag({ as: "wire", from: found.at, to: found.at, pressed: false });
    else {
      const only = onlyIt(found);
      if (only) onChoose(whole(only));
    }
  };
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") setDrag(null);
    const by = arrows[e.key];
    if (!by && e.key !== "Enter") return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (!here || (e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    setFitted(null);
    if (!keyed) {
      // The first key only shows the cursor.
      if (drag?.as === "wire") setCursor(drag.to);
      onKeyed(true);
    } else if (by) {
      const far = e.shiftKey ? 5 : 1;
      const next = plus(here, [by[0] * far, by[1] * far]);
      setCursor(next);
      if (drag?.as === "wire") setDrag({ ...drag, to: next });
    } else enter(here);
  };

  // Drawing ----------------------------------------------------------------
  const by = drag?.as === "move" && !same(drag.by, [0, 0]) ? drag.by : null;
  const what = drag?.as === "move" ? drag.what : null;
  const shown = useMemo(
    () => (by && what ? move(board, parts, what, by) : board),
    [board, parts, what, by],
  );
  const shownLegs = useMemo(() => legsOf(shown, parts), [shown, parts]);
  const level = useMemo(
    () => levels(shown, shownLegs, run),
    [shown, shownLegs, run],
  );
  // Lines and legs of one value are one path: they meet without a seam.
  const lines = useMemo(() => {
    const all = new Map<string, string>();
    const add = (at: Point, d: string) => {
      const value = level(at) ?? "";
      all.set(value, (all.get(value) ?? "") + d);
    };
    for (const w of shown.wires) add(from(w), stroke(w));
    shown.elements.forEach(({ part, at, inverted }, i) => {
      const shape = parts.get(part)?.shape;
      if (shape)
        legLines(shape, at, inverted).forEach((d, k) =>
          add(shownLegs[i][k], d),
        );
    });
    // Where they cross, 1 lies on top.
    return [...all].sort(([a], [b]) => (a < b ? -1 : 1));
  }, [shown, shownLegs, parts, level]);
  const wire = drag?.as === "wire" ? drag : null;
  const line = useMemo(
    () => (wire ? path(board, parts, wire.from, wire.to) : null),
    [board, parts, wire],
  );
  const dots = useMemo(() => joints(shown, shownLegs), [shown, shownLegs]);
  const signals = useMemo(
    () => new Map(run?.signals.map((s) => [s.name, s])),
    [run],
  );
  /** What the Tab key comes to is chosen. */
  const [reach, reachName] = useMemo(
    () =>
      (["elements", "names"] as const).map((kind) => (i: number) => {
        onKeyed(true);
        onChoose(choice({ [kind]: [i] }));
      }),
    [onChoose, onKeyed],
  );
  // Squares that would be too small to see are drawn as larger ones.
  let step = cell * view.zoom;
  while (step < 11) step *= 2;
  /** What the frame has caught so far is already seen as chosen. */
  const marked = drag?.as === "box" ? both(drag.with, inBox(drag)) : chosen;
  /** What is at the cursor, and what the next click or Enter would name. */
  const there = spot && hit(spot);
  const aimed =
    tool?.as !== "name" ? null : spot ? aim(spot) : goesOn ? null : pointer;
  /** The same with the keyboard. */
  const keyHint = wire
    ? texts.enterEnds
    : tool
      ? aimed && texts.enterNames
      : there && (there.as === "end" ? texts.enterBegins : texts.enterChooses);
  // The bar of what is chosen stands in the same place as the hint.
  const said = spot
    ? (keyHint ?? texts.goThere)
    : wire
      ? texts.joining
      : count(chosen)
        ? tool?.as === "name"
          ? texts.namingMore
          : null
        : tool?.as === "name"
          ? texts.naming
          : hover && !drag && !tool
            ? texts.legHint
            : !pressed &&
                !tool &&
                !drag &&
                [...signals.values()].some((s) => s.input)
              ? texts.help
              : null;
  return (
    <>
      <div ref={box} className="sheet" onKeyDown={keys}>
        <svg
          ref={svg}
          className="drawn"
          role="application"
          aria-label={t(texts.sheet)}
          // An empty sheet has nothing to go to.
          tabIndex={first ? 0 : -1}
          onKeyUp={(e) => {
            if (e.key === "Tab" && e.target === e.currentTarget) onKeyed(true);
          }}
          data-tool={taking?.as}
          data-drag={drag?.as}
          data-hover={hover && !drag ? true : undefined}
          onPointerDownCapture={leave}
          onPointerDown={down}
          onPointerMove={slide}
          onPointerUp={up}
          onPointerLeave={() => {
            mouse.current = null;
            setPointer(null);
            setHover(null);
          }}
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
          <rect
            data-screen
            width="100%"
            height="100%"
            fill={`url(#${cells})`}
          />
          <g
            data-view
            transform={`translate(${view.x} ${view.y}) scale(${view.zoom})`}
          >
            {!by && marked.wires.size > 0 && (
              <path
                data-screen
                className="band"
                d={shown.wires
                  .filter((_, i) => marked.wires.has(i))
                  .map(stroke)
                  .join("")}
              />
            )}
            {lines.map(([value, d]) => (
              <path
                key={value}
                className="line"
                data-value={value || undefined}
                d={d}
              />
            ))}
            {dots.map((p) => (
              <circle
                key={id(p)}
                className="dot"
                data-value={level(p)}
                cx={p[0] * cell}
                cy={p[1] * cell}
                r={2.6}
              />
            ))}
            {shown.elements.map((e, i) => (
              <Figure
                key={i}
                index={i}
                shape={parts.get(e.part)?.shape}
                at={e.at}
                inverted={e.inverted}
                joined
                label={titleOf(e.part)}
                chosen={marked.elements.has(i)}
                onFocus={reach}
              />
            ))}
            {shown.names.map((n, i) => {
              const signal = signals.get(n.name);
              return (
                <Tag
                  key={i}
                  index={i}
                  name={n}
                  value={signal?.value}
                  input={signal?.input === true}
                  chosen={marked.names.has(i)}
                  title={t(texts.help)}
                  onPress={onPress}
                  onFocus={reachName}
                />
              );
            })}
            <g data-screen className="over">
              {hover && !drag && !taking && (
                <circle
                  className="hover"
                  cx={hover[0] * cell}
                  cy={hover[1] * cell}
                  r={5}
                />
              )}
              {spot && (
                <path
                  className="cursor"
                  transform={`translate(${spot[0] * cell} ${spot[1] * cell}) scale(${Math.max(1, 1 / view.zoom)})`}
                  d="M-9 0H-5M5 0H9M0 -9V-5M0 5V9"
                />
              )}
              {there?.as === "end" && !tool && !wire && (
                <circle
                  className="hover"
                  cx={there.at[0] * cell}
                  cy={there.at[1] * cell}
                  r={5}
                />
              )}
              {line && (
                <path
                  className="loose"
                  d={`M${line.map(([x, y]) => `${x * cell} ${y * cell}`).join("L")}`}
                />
              )}
              {wire && (
                <circle
                  className="hover"
                  cx={wire.to[0] * cell}
                  cy={wire.to[1] * cell}
                  r={ends.has(id(wire.to)) ? 6 : 3}
                />
              )}
              {drag?.as === "box" && (
                <rect
                  className="choice"
                  x={Math.min(drag.from[0], drag.to[0]) * cell}
                  y={Math.min(drag.from[1], drag.to[1]) * cell}
                  width={Math.abs(drag.from[0] - drag.to[0]) * cell}
                  height={Math.abs(drag.from[1] - drag.to[1]) * cell}
                />
              )}
              {taking?.as === "part" && pointer && (
                <Figure
                  shape={shape}
                  at={pointer}
                  label={titleOf(taking.key)}
                  ghost={
                    shape && taken(board, parts, shape.size, pointer)
                      ? "taken"
                      : "free"
                  }
                />
              )}
              {aimed && (
                <circle
                  className="hover"
                  cx={aimed[0] * cell}
                  cy={aimed[1] * cell}
                  r={6}
                />
              )}
            </g>
          </g>
        </svg>
        <p className="hint" role="status">
          {said && t(said)}
          {said === texts.help && `. ${t(texts.legend)}.`}
        </p>
        <div className="zoom" role="group" aria-label={t(texts.zoom)}>
          <button
            type="button"
            aria-label={t(texts.zoomOut)}
            title={t(texts.zoomOut)}
            onClick={() => zoomAt(1 / 1.25, size[0] / 2, size[1] / 2)}
          >
            <Icon is="minus" />
          </button>
          <button
            type="button"
            aria-label={t(texts.zoomIn)}
            title={t(texts.zoomIn)}
            onClick={() => zoomAt(1.25, size[0] / 2, size[1] / 2)}
          >
            <Icon is="plus" />
          </button>
          <button
            type="button"
            aria-label={t(texts.fit)}
            title={t(texts.fit)}
            onClick={() => {
              setFitted(size);
              setOwn(false);
              fit();
            }}
          >
            <Icon is="fit" />
          </button>
        </div>
      </div>
      {children?.(([x, y]) => ({
        x: view.x + x * cell * view.zoom,
        y: view.y + y * cell * view.zoom,
        zoom: view.zoom,
      }))}
    </>
  );
}

const kinds = ["elements", "wires", "names"] as const;
const contains = (all: Choice, some: Choice) =>
  kinds.every((k) => [...some[k]].every((i) => all[k].has(i)));
const both = (a: Choice, b: Choice): Choice =>
  choice(Object.fromEntries(kinds.map((k) => [k, [...a[k], ...b[k]]])));
const less = (a: Choice, b: Choice): Choice =>
  choice(
    Object.fromEntries(
      kinds.map((k) => [k, [...a[k]].filter((i) => !b[k].has(i))]),
    ),
  );

const Tag = memo(function Tag({
  index,
  name: { name, at, shift = [0, 0] },
  value,
  input,
  chosen,
  title,
  onPress,
  onFocus,
}: {
  index: number;
  name: Name;
  value?: string;
  /** A person sets its value. */
  input: boolean;
  chosen: boolean;
  title: string;
  onPress: (signal: string) => void;
  onFocus: (index: number) => void;
}) {
  const side = shift[1] === 0 ? Math.sign(shift[0]) : 0;
  const [x, y] = plus(at, side ? [0, 0] : shift).map((n) => n * cell);
  const half = name.length * 3.6;
  // The digit is always between the name and the drawing.
  const digit = side < 0 ? x - 17 : side > 0 ? x + 4 : x + half + 3;
  const text = side < 0 ? x - 21 : side > 0 ? x + 21 : x;
  return (
    <g className="signal" data-chosen={chosen || undefined}>
      <circle
        className="dot"
        data-value={value}
        cx={at[0] * cell}
        cy={at[1] * cell}
        r={1.8}
      />
      <g
        className="tag"
        tabIndex={0}
        role="button"
        aria-label={name}
        aria-pressed={chosen}
        onFocus={(e) => {
          if (!chosen && e.currentTarget.matches(":focus-visible"))
            onFocus(index);
        }}
      >
        <Sign
          data-name={index}
          data-alone={side ? x + 5 * side : x}
          edged
          className="name"
          x={text}
          y={y + 4}
          textAnchor={side < 0 ? "end" : side > 0 ? "start" : "middle"}
        >
          {name}
        </Sign>
      </g>
      {value && (
        <g
          data-screen
          className={input ? "digit live" : "digit"}
          data-value={value}
          data-signal={input ? name : undefined}
          tabIndex={input ? 0 : undefined}
          role={input ? "switch" : undefined}
          aria-checked={input ? value === "1" : undefined}
          aria-label={input ? name : undefined}
          onKeyDown={
            input
              ? (e) => {
                  if (e.key !== "Enter" && e.key !== " ") return;
                  e.preventDefault();
                  e.stopPropagation();
                  onPress(name);
                }
              : undefined
          }
        >
          <rect x={digit} y={y - 6.5} width={13} height={13} rx={2} />
          <text x={digit + 6.5} y={y + 4.2}>
            {value}
          </text>
          {input && <title>{title}</title>}
        </g>
      )}
    </g>
  );
});

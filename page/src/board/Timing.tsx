import {
  useImperativeHandle,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { flushSync } from "react-dom";
import { useSpeech } from "../lib/language";
import { Name } from "../lib/Sign";
import { neat, type Signal } from "./run";
import type { Press } from "./sheet";
import { texts } from "./words";

/** The least height of a signal, and the greatest in a tall panel. */
const least = 26;
const most = 72;
const top = 22;
const high = 5;
/** Space after the last moment, so that there is where to click. */
const after = 1.12;

/** Gives the drawing for a picture. */
export type Take = () => SVGSVGElement | null;

/** Signals over time. Those of the inputs are drawn by the person. */
export function Timing({
  picture,
  signals,
  presses,
  time,
  end,
  tall = 0,
  onTime,
  onPress,
  onPresses,
}: {
  picture: RefObject<Take | null>;
  signals: Signal[];
  presses: Press[];
  /** The moment that the drawing shows. */
  time: number;
  /** The last moment that is known. */
  end: number;
  /** The room that the person has given it. The signals share it. */
  tall?: number;
  onTime: (time: number) => void;
  onPress: (signal: string, at: number) => void;
  onPresses: (all: Press[]) => void;
}) {
  const { t } = useSpeech();
  const [zoom, setZoom] = useState(1);
  const [wide, setWide] = useState(800);
  const [edge, setEdge] = useState<{ press: Press; at: number } | null>(null);
  const [cursor, setCursor] = useState(false);
  const watch = useRef<ResizeObserver | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const all = useRef<SVGSVGElement>(null);
  /** What is in sight, while a picture of it is taken. */
  const [part, setPart] = useState<[from: number, to: number] | null>(null);
  const sight = useRef<SVGSVGElement>(null);
  const left = 20 + Math.max(24, ...signals.map((s) => s.name.length * 7.6));
  const range = Math.max(20, end * after);
  const unit = ((wide - left - 16) / range) * zoom;
  const width = left + range * unit + 8;
  const share = Math.floor((tall - top - 6) / Math.max(1, signals.length));
  const row = Math.min(most, Math.max(least, share));
  const low = row - 7;
  const height = top + signals.length * row + 6;
  const x = (at: number) => left + at * unit;
  const step = nice(56 / unit);
  const ticks = Array.from({ length: Math.floor(range / step) + 1 }, (_, i) =>
    neat(i * step),
  );
  // The picture has what the person sees: an enlarged diagram gives the part in
  // sight, with the names beside it.
  useImperativeHandle(picture, () => () => {
    if (!box.current) return null;
    const { scrollLeft, clientWidth } = box.current;
    const from = Math.max(0, (scrollLeft - left) / unit);
    const to = Math.min(end, (scrollLeft + clientWidth - left) / unit);
    if (to <= from || (from === 0 && to === end)) return all.current;
    flushSync(() => setPart([from, to]));
    // It is copied at once, before the window is drawn again.
    queueMicrotask(() => flushSync(() => setPart(null)));
    return sight.current;
  });
  const lines = { left, row, low, height };
  const place = (e: PointerEvent<SVGSVGElement>) => {
    const at = e.currentTarget.getBoundingClientRect();
    return [e.clientX - at.x, e.clientY - at.y];
  };
  /** Whole moments when they can be told apart, and never before the start. */
  const moment = (px: number) => {
    const at = Math.max(0, (px - left) / unit);
    const part = unit < 4 ? nice(4 / unit) : unit > 60 ? 0.1 : 1;
    return neat(Math.round(at / part) * part);
  };
  /** A change nearby is what the person means. */
  const change = (px: number) => {
    let best = moment(px);
    let far = 5;
    for (const s of signals)
      for (const [at] of s.changes)
        if (Math.abs(x(at) - px) < far) {
          far = Math.abs(x(at) - px);
          best = at;
        }
    return best;
  };
  const down = (e: PointerEvent<SVGSVGElement>) => {
    if (e.button !== 0) return;
    const [px, py] = place(e);
    if (px < left - 6) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const signal = signals.at(Math.floor((py - top) / row));
    if (py > top && signal?.input) {
      const near = presses.find(
        (p) =>
          p.signal === signal.name && p.at > 0 && Math.abs(x(p.at) - px) < 6,
      );
      if (near) setEdge({ press: near, at: near.at });
      else onPress(signal.name, moment(px));
      return;
    }
    setCursor(true);
    onTime(change(px));
  };
  const slide = (e: PointerEvent<SVGSVGElement>) => {
    const [px] = place(e);
    if (edge) {
      const at = Math.max(1, moment(px));
      if (at !== edge.at) setEdge({ ...edge, at });
    } else if (cursor) onTime(change(px));
  };
  const up = (e: PointerEvent<SVGSVGElement>) => {
    setCursor(false);
    if (!edge) return;
    setEdge(null);
    const { press } = edge;
    const at = Math.max(1, moment(place(e)[0]));
    if (at === press.at) return;
    // The core may have given the presses anew while the hand held one.
    const isHeld = (p: Press) => p.signal === press.signal && p.at === press.at;
    // A front that passes its neighbour takes the pulse away.
    const [a, b] = [Math.min(at, press.at), Math.max(at, press.at)];
    onPresses(
      presses
        .filter(
          (p) => isHeld(p) || p.signal !== press.signal || p.at < a || p.at > b,
        )
        .map((p) => (isHeld(p) ? { ...p, at } : p)),
    );
  };
  return (
    <div
      className="timing"
      tabIndex={0}
      role="group"
      aria-label={t(texts.diagram)}
      ref={(node) => {
        box.current = node;
        watch.current?.disconnect();
        if (!node) return;
        watch.current = new ResizeObserver(([e]) =>
          setWide(e.contentRect.width),
        );
        watch.current.observe(node);
      }}
      onWheel={(e) => {
        if (e.ctrlKey || e.metaKey)
          setZoom((z) => Math.min(400, Math.max(1, z * Math.exp(-e.deltaY / 90)))); // prettier-ignore
      }}
    >
      <svg
        ref={all}
        className="wave"
        width={width}
        height={height}
        role="img"
        aria-label={t(texts.diagram)}
        data-edge={edge ? true : undefined}
        onPointerDown={down}
        onPointerMove={slide}
        onPointerUp={up}
        onPointerCancel={() => {
          setEdge(null);
          setCursor(false);
        }}
      >
        <Lines
          {...{ ...lines, signals, ticks, x, end }}
          under={(s) =>
            s.input && (
              <rect
                data-screen
                className="live"
                x={left}
                width={width - left}
                height={row}
              >
                <title>{t(texts.diagramHint)}</title>
              </rect>
            )
          }
          over={(s) =>
            edge?.press.signal === s.name && (
              <path
                data-screen
                className="edge"
                d={`M${x(edge.at)} 0V${row}`}
              />
            )
          }
        />
        <path
          data-screen
          className="now"
          d={`M${x(time)} ${top - 6}V${height}`}
        />
      </svg>
      {part && (
        <svg ref={sight} className="wave" width={wide} height={height}>
          <Lines
            {...lines}
            signals={signals.map((s) => within(s, part))}
            ticks={ticks.filter((at) => at >= part[0] && at <= part[1])}
            x={(at) => left + (at - part[0]) * unit}
            end={part[1]}
          />
        </svg>
      )}
      {end === 0 && (
        <p className="initial" style={{ paddingInlineStart: left }}>
          {t(texts.initial)}
        </p>
      )}
    </div>
  );
}

/** The scale, and under it each signal with its name. */
function Lines({
  signals,
  ticks,
  x,
  end,
  left,
  row,
  low,
  height,
  under,
  over,
}: {
  signals: Signal[];
  ticks: number[];
  x: (at: number) => number;
  end: number;
  left: number;
  row: number;
  low: number;
  height: number;
  under?: (signal: Signal) => ReactNode;
  over?: (signal: Signal) => ReactNode;
}) {
  return (
    <>
      {ticks.map((at) => (
        <g key={at}>
          {/* Nothing to compare yet, and the hint stands in this place. */}
          {end > 0 && (
            <path className="guide" d={`M${x(at)} ${top - 4}V${height}`} />
          )}
          <text className="time" x={x(at)} y={12}>
            {at}
          </text>
        </g>
      ))}
      {signals.map((s, i) => (
        <g
          key={s.name}
          transform={`translate(0 ${top + i * row})`}
          data-row={s.name}
        >
          {under?.(s)}
          <Name className="name" x={left - 10} y={row / 2 + 4}>
            {s.name}
          </Name>
          {s.digits ? (
            <Word signal={s} {...{ x, end, low }} />
          ) : (
            <path className="signal" d={drawing(s, x, end, low)} />
          )}
          {(s.digits ? [] : free(s, end)).map(([a, b]) => (
            <path
              key={a}
              className="signal free"
              strokeDasharray="3 3"
              d={`M${x(a)} ${(high + low) / 2}H${x(b)}`}
            />
          ))}
          {over?.(s)}
        </g>
      ))}
    </>
  );
}

/** The signal in a part of the time. It begins with the value it has there. */
function within(signal: Signal, [from, to]: [number, number]): Signal {
  const changes = signal.changes
    .filter(([at], i, all) => at <= to && (all[i + 1]?.[0] ?? to) > from)
    .map(([at, value]): Signal["changes"][number] => [Math.max(at, from), value]); // prettier-ignore
  return { ...signal, changes };
}

/** Several signals as one: each number stands in a box as long as it lasts. */
function Word({
  signal: { changes },
  x,
  end,
  low,
}: {
  signal: Signal;
  x: (at: number) => number;
  end: number;
  low: number;
}) {
  const middle = (high + low) / 2;
  const boxes = changes.flatMap(([at, value], i) => {
    if (at > end) return [];
    const [a, b] = [x(at), x(Math.min(end, changes[i + 1]?.[0] ?? end))];
    return b > a ? [{ a, b, value, first: i === 0 }] : [];
  });
  return (
    <>
      <path
        className="signal"
        d={boxes
          .map(({ a, b, first }) => {
            const s = Math.min(3, (b - a) / 2);
            const begin = first ? `M${a} ${low}V${high}` : `M${a} ${middle}L${a + s} ${high}`; // prettier-ignore
            const back = first ? `H${a}` : `H${a + s}L${a} ${middle}`;
            return `${begin}H${b - s}L${b} ${middle}L${b - s} ${low}${back}`;
          })
          .join("")}
      />
      {boxes.map(({ a, b, value }) =>
        // A number without room is left out: the table and a zoom show it.
        b - a > value.length * 7 + 8 ? (
          <text key={a} className="word" x={(a + b) / 2} y={middle + 4}>
            {value}
          </text>
        ) : null,
      )}
    </>
  );
}

/** 1, 2 or 5 with zeros, and not less than asked. */
function nice(least: number): number {
  const ten = 10 ** Math.floor(Math.log10(least));
  return neatly([1, 2, 5, 10].map((n) => n * ten).find((n) => n >= least) ?? 1);
}
const neatly = (n: number) => Number(n.toPrecision(3));

const level = (value: string, low: number) =>
  value === "1" ? high : value === "0" ? low : (high + low) / 2;

function drawing(
  { changes }: Signal,
  x: (at: number) => number,
  end: number,
  low: number,
): string {
  let d = "";
  changes.forEach(([at, value], i) => {
    if (at > end) return;
    const to = changes[i + 1]?.[0] ?? end;
    const y = level(value, low);
    d +=
      value === "z"
        ? `M${x(Math.min(to, end))} ${y}`
        : `${i ? "L" : "M"}${x(at)} ${y}H${x(Math.min(to, end))}`;
  });
  return d;
}

/** While nothing drives a line its level is unknown. */
const free = ({ changes }: Signal, end: number): [number, number][] =>
  changes.flatMap(([at, value], i) =>
    value === "z" && at <= end
      ? [[at, Math.min(end, changes[i + 1]?.[0] ?? end)]]
      : [],
  );

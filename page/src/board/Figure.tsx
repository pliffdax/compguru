import { memo } from "react";
import {
  circled,
  legible,
  type Leg,
  type Point,
  type Shape,
  type Wire,
} from "./sheet";

/** Pixels in a cell of the sheet when it is shown as it is. */
export const cell = 13;
/** The circle of an inverted leg. */
const r = 3.5;

/** A line of the sheet, for a path. */
export const stroke = ([a, b, c, d]: Wire) =>
  `M${a * cell} ${b * cell}L${c * cell} ${d * cell}`;

/** The legs of an element as such lines. A circle stands before its leg. */
export const legLines = (
  { left, right, size }: Shape,
  [x, y]: Point,
  inverted?: number[],
) =>
  [...left, ...right].map((leg, i) => {
    const out = i < left.length ? -1 : 1;
    const frame = (out < 0 ? x : x + size[0]) * cell;
    const start = circled(leg, i + 1, inverted) ? 2 * r : 0;
    return `M${frame + out * start} ${(y + leg.row) * cell}H${frame + out * cell}`;
  });

/** One element: a frame with fields for the names of its legs. */
export const Figure = memo(function Figure({
  shape,
  at: [x, y],
  inverted,
  joined,
  label,
  chosen,
  ghost,
  index,
  onFocus,
}: {
  /** Nothing until the core has said how it looks. */
  shape?: Shape;
  at: Point;
  inverted?: number[];
  /** Its legs are drawn already, together with the lines of the sheet. */
  joined?: boolean;
  label: string;
  chosen?: boolean;
  /** Not on the sheet yet. `taken` says that it cannot stand here. */
  ghost?: "free" | "taken";
  index?: number;
  onFocus?: (index: number) => void;
}) {
  const [w, h] = (shape?.size ?? [4, 4]).map((n) => n * cell);
  const column = (shape?.column ?? 0) * cell;
  const fields = shape?.fields ?? 0;
  const all = [...(shape?.left ?? []), ...(shape?.right ?? [])];
  const from = fields ? column : 0;
  const to = fields === 2 ? w - column : w;
  const title = shape?.title ?? "…";
  // Three capitals do not fit into a column of two cells. As small as the
  // names of the legs, they stand on the line of the first of them.
  const small = to - from < 0.7 * cell * title.length;
  const middle = h <= 2 * cell ? h / 2 + 5 : 1.5 * cell;
  return (
    <g
      transform={`translate(${x * cell} ${y * cell})`}
      className="part"
      data-ghost={ghost}
      data-chosen={chosen || undefined}
      data-element={index}
      tabIndex={index === undefined ? undefined : 0}
      role={index === undefined ? undefined : "button"}
      aria-pressed={index === undefined ? undefined : Boolean(chosen)}
      aria-label={index === undefined ? undefined : label}
      onFocus={(e) => {
        // A click chooses in its own way.
        const byKeys = e.currentTarget.matches(":focus-visible");
        if (index !== undefined && !chosen && byKeys) onFocus?.(index);
      }}
    >
      {shape && !joined && (
        <path className="line" d={legLines(shape, [0, 0], inverted).join("")} />
      )}
      {all.map(
        (leg, i) =>
          circled(leg, i + 1, inverted) && (
            <circle
              key={i}
              cx={i < (shape?.left.length ?? 0) ? -r : w + r}
              cy={leg.row * cell}
              r={r}
            />
          ),
      )}
      <rect className="body" width={w} height={h} />
      {shape?.left.map(
        (leg, i) =>
          leg.slash !== 0 && (
            <Slash key={i} leg={leg} circle={circled(leg, i + 1, inverted)} />
          ),
      )}
      {fields > 0 && <path d={`M${column} 0V${h}`} />}
      {fields === 2 && <path d={`M${w - column} 0V${h}`} />}
      {shape?.left_lines.map(([text, row], i) => (
        <g key={i}>
          <path d={`M0 ${row * cell}H${column}`} />
          {text && (
            <text className="group" x={column + 4} y={row * cell + 10}>
              {text}
            </text>
          )}
        </g>
      ))}
      {shape?.right_lines.map(([text, row], i) => (
        <g key={i}>
          <path d={`M${w - column} ${row * cell}H${w}`} />
          {text && (
            <text
              className="group"
              data-side="right"
              x={w - column - 4}
              y={row * cell + 10}
            >
              {text}
            </text>
          )}
        </g>
      ))}
      {shape?.left.map((l, i) => (
        <text key={i} className="leg" x={column / 2} y={l.row * cell + 4}>
          {legible(l.label)}
        </text>
      ))}
      {shape?.right.map((l, i) => (
        <text key={i} className="leg" x={w - column / 2} y={l.row * cell + 4}>
          {legible(l.label)}
        </text>
      ))}
      <text
        className="title"
        x={(from + to) / 2}
        y={small ? cell + 4 : middle}
        style={small ? { fontSize: 10 } : undefined}
      >
        {title}
      </text>
    </g>
  );
});

/** An input that answers to an edge: the sign crosses the frame or the leg. */
const Slash = ({ leg, circle }: { leg: Leg; circle: boolean }) => (
  <path
    className="slash"
    d={`M${circle ? -2 * r - 5.5 : -2.5} ${leg.row * cell + 4}l5 -8`}
  />
);

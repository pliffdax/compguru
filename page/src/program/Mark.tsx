import { useState, type KeyboardEvent } from "react";
import { useSpeech } from "../board";
import { texts } from "./words";

/** A digit at the end of a line, as on a sheet of the editor. */
function Digit({
  x,
  y,
  name,
  on,
  onPress,
}: {
  x: number;
  y: number;
  name: string;
  on: boolean;
  onPress?: () => void;
}) {
  const side = onPress ? -1 : 1;
  const press = onPress && {
    role: "switch",
    tabIndex: 0,
    "aria-label": name,
    "aria-checked": on,
    onClick: onPress,
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key !== " " && e.key !== "Enter") return;
      e.preventDefault();
      onPress();
    },
  };
  return (
    <>
      <g className="digit" data-live={onPress && true} {...press}>
        <rect x={x - 9} y={y - 11} width="18" height="22" rx="2" />
        <text x={x} y={y + 5.5}>
          {on ? 1 : 0}
        </text>
      </g>
      <text x={x + side * 24} y={y + 5.5}>
        {name}
      </text>
    </>
  );
}

/**
 * The mark at work on a sheet: the chip is a half adder. What is 1 is copper,
 * as in every circuit of the program. Its lines and edges lie on the squares: 16
 * units here are one of them.
 */
export function Mark() {
  const { t } = useSpeech();
  const [[a, b], set] = useState([true, false]);
  const [s, p] = [a !== b, a && b];
  const line = (on: boolean, d: string) => (
    <path className="line" data-on={on || undefined} d={d} />
  );
  return (
    <figure className="working">
      <svg viewBox="0 0 440 320" role="group" aria-label={t(texts.try)}>
        {line(a, "M84 160H146")}
        {line(b, "M84 240H146")}
        {line(s, "M294 160H356")}
        {line(p, "M294 240H356")}
        <g className="chip" transform="translate(69.74 29.4) scale(6.261)">
          <path d="M14.5 15.75H17.743A0.6 0.6 0 0 1 18.312 16.159A6 6 0 0 0 29.688 16.159A0.6 0.6 0 0 1 30.257 15.75H33.5A2 2 0 0 1 35.5 17.75V36.75A2 2 0 0 1 33.5 38.75H14.5A2 2 0 0 1 12.5 36.75V17.75A2 2 0 0 1 14.5 15.75Z" />
          <circle cx="24" cy="14.25" r="5" />
        </g>
        <Digit x={68} y={160} name="a" on={a} onPress={() => set([!a, b])} />
        <Digit x={68} y={240} name="b" on={b} onPress={() => set([a, !b])} />
        <Digit x={372} y={160} name="s" on={s} />
        <Digit x={372} y={240} name="p" on={p} />
      </svg>
      <figcaption>{t(texts.try)}</figcaption>
    </figure>
  );
}

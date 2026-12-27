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
 * as in every circuit of the program.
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
        {line(a, "M78 139H146")}
        {line(b, "M78 199H146")}
        {line(s, "M294 139H362")}
        {line(p, "M294 199H362")}
        <g className="chip" transform="translate(76 27) scale(6)">
          <path d="M14.5 15.75H17.743A0.6 0.6 0 0 1 18.312 16.159A6 6 0 0 0 29.688 16.159A0.6 0.6 0 0 1 30.257 15.75H33.5A2 2 0 0 1 35.5 17.75V36.75A2 2 0 0 1 33.5 38.75H14.5A2 2 0 0 1 12.5 36.75V17.75A2 2 0 0 1 14.5 15.75Z" />
          <circle cx="24" cy="14.25" r="5" />
        </g>
        <Digit x={62} y={139} name="a" on={a} onPress={() => set([!a, b])} />
        <Digit x={62} y={199} name="b" on={b} onPress={() => set([a, !b])} />
        <Digit x={378} y={139} name="s" on={s} />
        <Digit x={378} y={199} name="p" on={p} />
      </svg>
      <figcaption>{t(texts.try)}</figcaption>
    </figure>
  );
}

import { useState } from "react";
import { Icon } from "../lib/Icon";
import type { Size } from "./families";

/** The next size, or the same one at the end of the row. */
export const grown = (
  { min, max, double, step = 1 }: Size,
  now: number,
  up: boolean,
) => {
  if (!double) return Math.min(max, Math.max(min, now + (up ? step : -step)));
  const next = up ? now * 2 : now / 2;
  return next < min || next > max ? now : next;
};

/** A small number with a button on each side. It can be typed as well. */
export function Stepper({
  size,
  name,
  value,
  onChange,
}: {
  size: Size;
  name: string;
  value: number;
  onChange: (value: number) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  const { min, max, double } = size;
  const good = (n: number) =>
    Number.isInteger(n) &&
    n >= min &&
    n <= max &&
    (!double || Number.isInteger(Math.log2(n)));
  const button = (up: boolean) => {
    const next = grown(size, value, up);
    return (
      <button
        type="button"
        tabIndex={-1}
        aria-label={`${name} ${up ? "+" : "−"}`}
        disabled={next === value}
        onClick={() => onChange(next)}
      >
        <Icon is={up ? "plus" : "minus"} />
      </button>
    );
  };
  return (
    <span className="stepper">
      {button(false)}
      <input
        inputMode="numeric"
        aria-label={name}
        value={typed ?? value}
        aria-invalid={typed !== null || undefined}
        onFocus={(e) => e.target.select()}
        onKeyDown={(e) => {
          if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
          e.preventDefault();
          setTyped(null);
          onChange(grown(size, value, e.key === "ArrowUp"));
        }}
        onChange={(e) => {
          const n = Number(e.target.value);
          setTyped(good(n) ? null : e.target.value);
          if (good(n)) onChange(n);
        }}
        onBlur={() => setTyped(null)}
      />
      {button(true)}
    </span>
  );
}

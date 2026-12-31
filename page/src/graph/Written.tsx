import { useLayoutEffect, useRef, useState } from "react";

/** The text of a block, written where it stands. It counts when the person has
 * finished it: with Enter, or by going on elsewhere. */
export function Written({
  name,
  value,
  at,
  wide,
  zoom,
  onChange,
  onDone,
}: {
  name: string;
  value: string;
  /** The middle of the block in the sheet. */
  at: { left: number; top: number };
  wide: number;
  zoom: number;
  onChange: (text: string) => void;
  onDone: (byKeys: boolean) => void;
}) {
  const [typed, setTyped] = useState(value);
  const field = useRef<HTMLInputElement>(null);
  /** The focus leaves the field once more after a key has decided on it. */
  const decided = useRef(false);
  useLayoutEffect(() => {
    field.current?.focus({ preventScroll: true });
    field.current?.select();
  }, []);
  const done = (stores: boolean, byKeys: boolean) => {
    if (decided.current) return;
    decided.current = true;
    if (stores && typed.trim() !== value) onChange(typed.trim());
    onDone(byKeys);
  };
  return (
    <input
      ref={field}
      className="written"
      data-long={typed.length > 14 || undefined}
      aria-label={name}
      value={typed}
      maxLength={1000}
      spellCheck={false}
      autoCapitalize="off"
      autoComplete="off"
      style={{
        ...at,
        inlineSize: `max(${wide}px, ${typed.length + 3}ch)`,
        fontSize: Math.max(12, 12 * zoom),
      }}
      onChange={(e) => setTyped(e.target.value)}
      onBlur={() => done(true, false)}
      onKeyDown={(e) => {
        if (e.key !== "Escape" && e.key !== "Enter") return;
        e.preventDefault();
        e.stopPropagation();
        done(e.key === "Enter", true);
      }}
    />
  );
}

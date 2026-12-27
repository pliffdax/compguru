import { useRef, type RefObject } from "react";

/**
 * The edge of a panel, which a person pulls to give it more room. Two clicks
 * give the panel its own size again.
 */
export function Splitter({
  of,
  side,
  name,
  least,
  spare,
  onSize,
}: {
  /** What gets the new size. */
  of: RefObject<HTMLElement | null>;
  side: "top" | "left";
  name: string;
  least: number;
  /** What must be left of the page for the sheet. */
  spare: number;
  onSize: (size: number | undefined) => void;
}) {
  const from = useRef<{ at: number; size: number } | null>(null);
  const long = side === "top" ? "height" : "width";
  const now = () => of.current?.getBoundingClientRect()[long] ?? 0;
  const most = () => {
    const page = of.current?.closest(".board-page")?.getBoundingClientRect();
    return Math.max(least, (page?.[long] ?? 0) - spare);
  };
  const put = (size: number) =>
    onSize(Math.round(Math.min(most(), Math.max(least, size))));
  return (
    <div
      className="splitter"
      data-side={side}
      role="separator"
      aria-orientation={side === "top" ? "horizontal" : "vertical"}
      aria-label={name}
      title={name}
      tabIndex={0}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = { at: side === "top" ? e.clientY : e.clientX, size: now() }; // prettier-ignore
      }}
      onPointerMove={(e) => {
        if (!from.current) return;
        const { at, size } = from.current;
        const by = at - (side === "top" ? e.clientY : e.clientX);
        if (by) put(size + by);
      }}
      onPointerUp={() => (from.current = null)}
      onPointerCancel={() => (from.current = null)}
      onDoubleClick={() => onSize(undefined)}
      onKeyDown={(e) => {
        const by = { ArrowUp: 16, ArrowLeft: 16, ArrowDown: -16, ArrowRight: -16 }[e.key]; // prettier-ignore
        if (!by) return;
        e.preventDefault();
        e.stopPropagation();
        put(now() + by);
      }}
    />
  );
}

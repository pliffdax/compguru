import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
  type Ref,
  type RefObject,
} from "react";

/** A drawing keeps at least so much of its size, or its letters are too small. */
const most = 0.8;

/**
 * A box for wide content. Its edges show on which side there is more, and only
 * then it is a stop of the Tab key.
 */
export function Scroll({
  label,
  className,
  ref,
  children,
}: {
  /** What is inside, for those who do not see it. */
  label: string;
  className: string;
  ref?: RefObject<HTMLDivElement | null>;
  children: ReactNode;
}) {
  const own = useRef<HTMLDivElement>(null);
  const box = ref ?? own;
  const [more, setMore] = useState("");
  const said = useRef(more);
  const look = useCallback(() => {
    const el = box.current;
    if (!el) return;
    // Only a drawing with a `viewBox` becomes smaller as a whole. Another one
    // would keep its size in a smaller box and lose its edge, so it scrolls.
    const drawing = el.querySelector(":scope > svg");
    const wide = drawing?.hasAttribute("viewBox")
      ? Number(drawing.getAttribute("width"))
      : NaN;
    const fits = wide > el.clientWidth && wide * most <= el.clientWidth;
    el.toggleAttribute("data-fit", fits);
    const before = Math.abs(el.scrollLeft);
    const after = el.scrollWidth - el.clientWidth - before;
    const now = [before > 1 && "start", after > 1 && "end"];
    const next = now.filter(Boolean).join(" ");
    if (next === said.current) return;
    said.current = next;
    setMore(next);
  }, [box]);
  // The content may have become wider with any change of it.
  useEffect(look);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    // A drawing that is fitted changes the height of its box. In the next
    // frame that is no change inside the observer's own turn, which WebKit
    // reports as an error of the page.
    let frame = 0;
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(look);
    });
    watch.observe(el);
    return () => {
      cancelAnimationFrame(frame);
      watch.disconnect();
    };
  }, [box, look]);
  return (
    <div className="scroll" data-more={more || undefined}>
      <div
        ref={box as Ref<HTMLDivElement>}
        className={className}
        onScroll={look}
        {...(more && { tabIndex: 0, role: "group", "aria-label": label })}
      >
        {children}
      </div>
    </div>
  );
}

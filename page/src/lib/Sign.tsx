import { useLayoutEffect, useRef, type ReactNode, type SVGProps } from "react";
import { overline } from "./overline";

/**
 * A name with a bar, with a lower index or, as `Q^{t+1}`, with an upper one,
 * and a letter that stands alone. Words stay as they are.
 */
const names =
  /(¬)?(?<![\p{L}\d_])(RG|\p{L})(_?\d{1,2}|_[a-z]|_\{[^}]+\})?(['′]|(?<=[\d}])″)?(?:\^\{([^}]+)\})?(?![\p{L}\d_])|¬(?=\()/gu;

/**
 * Letters of a name. The bar is a line of `Lettering`, the only text that may
 * hold them.
 */
export const Letters = ({
  children: name,
  bar,
  upright,
}: {
  children: string;
  bar?: boolean;
  upright?: boolean;
}) => (
  <tspan
    data-bar={bar || undefined}
    fontStyle={!upright && slanted(name) ? "italic" : undefined}
  >
    {name}
  </tspan>
);

/** Variables and signals are slanted, the names of units are not. */
const slanted = (name: string) => /^\p{L}['′″]*$/u.test(name);

/** An index of a drawing: only a letter that stands alone is slanted. */
const Index = ({ children }: { children: string }) =>
  children
    .split(/(?<![\p{L}\d])([a-z])(?![\p{L}\d])/u)
    .map((part, i) => (i % 2 ? <Letters key={i}>{part}</Letters> : part));

export const Low = ({ children }: { children: string }) => (
  <>
    <tspan dy="0.25em" fontSize="0.74em">
      <Index>{children}</Index>
    </tspan>
    {/* Zero width: it only brings the next letter back to the line. */}
    <tspan dy="-0.185em">{"\u200b"}</tspan>
  </>
);

/**
 * A text of a drawing with so many bars over its letters. They are lines of
 * their own, because those of a font stand too high and at one height for all.
 * With `edged` the lines of the drawing keep off the letters: a light copy lies
 * under the whole text, since the edge of an index would cover its letter.
 */
export function Lettering({
  bars,
  edged,
  children,
  ...place
}: SVGProps<SVGTextElement> & { bars: number; edged?: boolean }) {
  const text = useRef<SVGTextElement>(null);
  useLayoutEffect(() => {
    if (!bars) return;
    let current = true;
    const draw = () => {
      if (current && text.current) overline(text.current);
    };
    draw();
    // Its font may still be on the way.
    if (document.fonts.status !== "loaded")
      void document.fonts.ready.then(draw);
    return () => {
      current = false;
    };
  });
  return (
    <>
      {edged && (
        <text {...place} className="edge" aria-hidden>
          {children}
        </text>
      )}
      <text ref={text} {...place}>
        {children}
      </text>
      {Array.from({ length: bars }, (_, i) => (
        <line key={i} className="over" />
      ))}
    </>
  );
}

/**
 * `¬x1` in a drawing: x with a bar and a lower index. A slant and a shift are
 * attributes, because a style does not reach a file or a document.
 */
export function Name({
  children: text,
  ...place
}: SVGProps<SVGTextElement> & { children: string; edged?: boolean }) {
  const parts: ReactNode[] = [];
  let bars = 0;
  let at = 0;
  for (const m of text.matchAll(names)) {
    const [whole, bar, letter, index, stroke = "", over] = m;
    if (!letter) continue;
    // `S_{4}^{″}` and `S4″` are one name, its strokes stand by the letter.
    const [prime, power] = /^['′″]+$/.test(over ?? "") ? [over, ""] : [stroke, over]; // prettier-ignore
    // A letter of the language is a word: `і`, `та`.
    if (!(bar || index || power || /[A-Za-z]/.test(letter))) continue;
    parts.push(text.slice(at, m.index));
    at = m.index + whole.length;
    if (bar) bars++;
    parts.push(
      <Letters key={at} bar={!!bar}>
        {letter + prime.replace("'", "′")}
      </Letters>,
    );
    if (index)
      parts.push(<Low key={`${at}-low`}>{index.replace(/[_{}]/g, "")}</Low>);
    if (power)
      parts.push(
        <tspan key={`${at}-high`} dy="-0.45em" fontSize="0.74em">
          <Index>{power}</Index>
        </tspan>,
        <tspan key={`${at}-down`} dy="0.333em">
          {"\u200b"}
        </tspan>,
      );
  }
  parts.push(text.slice(at));
  return (
    <Lettering bars={bars} {...place}>
      {parts}
    </Lettering>
  );
}

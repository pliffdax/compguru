import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react"; // prettier-ignore
import { useSpeech } from "../lib/language";
import type { Memory } from "./run";
import { texts } from "./words";

const high = 24;
/** Rows of the window over the words. */
const shown = 12;

/**
 * The words of a memory as a table: the address, the word as a number, and its
 * bits under the signals that they go to. Only the rows in sight are drawn.
 */
export function Contents({
  words,
  now,
  most,
  width,
  legs,
  onChange,
}: {
  words: number[];
  now?: Memory;
  /** How many words there are. */
  most: number;
  width: number;
  /** Names of the outputs from the highest bit. */
  legs: string[];
  onChange: (words: number[]) => void;
}) {
  const { t } = useSpeech();
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  /** The cell that the keys go to. Column 0 is the word as a number. */
  const [at, setAt] = useState<[row: number, column: number]>([0, 1]);
  const long = Math.ceil(width / 4);
  const addresses = Math.max(1, Math.ceil(Math.log2(most) / 4));
  const hex = (n: number, digits: number) =>
    n.toString(16).toUpperCase().padStart(digits, "0");
  const bit = (word: number, k: number) => Math.floor(word / 2 ** (width - k)) % 2; // prettier-ignore

  const put = (row: number, next: number[]) => {
    const all = [...words];
    while (all.length < row) all.push(0);
    all.splice(row, next.length, ...next);
    while (all.length && !all[all.length - 1]) all.pop();
    onChange(all.slice(0, most));
  };
  const set = (row: number, k: number, on: boolean) => {
    const word = words[row] ?? 0;
    if ((bit(word, k) === 1) !== on)
      put(row, [word + (on ? 1 : -1) * 2 ** (width - k)]);
  };
  const go = (row: number, column: number) => {
    const next = Math.min(most - 1, Math.max(0, row));
    setAt([next, Math.min(width, Math.max(0, column))]);
    show(box, next);
  };
  // The word that is read comes into sight, unless a person is at work there.
  const reads = now?.reads;
  useLayoutEffect(() => {
    if (reads !== undefined && box.current !== document.activeElement)
      show(box, reads);
  }, [reads]);

  const keys = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const [row, column] = at;
    const moves: Record<string, [number, number]> = {
      ArrowUp: [row - 1, column],
      ArrowDown: [row + 1, column],
      ArrowLeft: [row, column - 1],
      ArrowRight: [row, column + 1],
      Home: [row, 0],
      End: [row, width],
      PageUp: [row - shown, column],
      PageDown: [row + shown, column],
      Enter: [row + 1, column],
    };
    if (e.key in moves) go(...moves[e.key]);
    else if (e.key === "Delete" || e.key === "Backspace") put(row, [0]);
    else if (column && e.key === " ")
      set(row, column, !bit(words[row] ?? 0, column));
    else if (column && /^[01]$/.test(e.key)) {
      set(row, column, e.key === "1");
      // The next word follows, as in a text.
      if (column < width) go(row, column + 1);
      else if (row + 1 < most) go(row + 1, 1);
    } else if (!column && /^[0-9a-f]$/i.test(e.key))
      // A new digit pushes the others to the left.
      put(row, [((words[row] ?? 0) * 16 + parseInt(e.key, 16)) % 2 ** width]);
    else return;
    // The sheet has the same keys for its elements.
    e.preventDefault();
    e.stopPropagation();
  };

  const first = Math.max(0, Math.floor(top / high) - 2);
  const rows = Array.from(
    { length: Math.min(shown + 5, most - first) },
    (_, k) => first + k,
  );
  const names = now?.names.slice(-width) ?? [];
  // The names stand upright over the legs.
  const head =
    26 + Math.min(64, 9 * Math.max(0, ...names.map((n) => n.length)));
  const columns = `${Math.max(5, addresses + 1)}ch ${Math.max(4, long + 1)}ch repeat(${width}, 22px)`;
  const cell = (row: number, column: number) => ({
    id: `${id}-${row}-${column}`,
    role: "gridcell",
    "aria-selected": at[0] === row && at[1] === column,
    onPointerDown: () => setAt([row, column]),
  });
  return (
    <fieldset className="contents">
      <legend>
        {t(texts.words)}, {most} × {width}
      </legend>
      <div
        ref={box}
        role="grid"
        tabIndex={0}
        aria-label={t(texts.words)}
        aria-rowcount={most}
        aria-activedescendant={`${id}-${at[0]}-${at[1]}`}
        style={{
          blockSize: Math.min(shown, most) * high + head,
          scrollPaddingBlockStart: head,
        }}
        onScroll={(e) => setTop(e.currentTarget.scrollTop)}
        onKeyDown={keys}
        onCopy={(e) => {
          e.preventDefault();
          const lines = words.map((w) => w.toString(2).padStart(width, "0"));
          e.clipboardData.setData("text/plain", lines.join("\n"));
        }}
        onPaste={(e) => {
          e.preventDefault();
          const next = read(e.clipboardData.getData("text/plain"), width);
          if (next) put(at[0], next.slice(0, most - at[0]));
        }}
      >
        <div
          role="row"
          className="heads"
          style={{ gridTemplateColumns: columns, blockSize: head }}
        >
          <span role="columnheader">{t(texts.address)}</span>
          <span role="columnheader">{t(texts.hex)}</span>
          {legs.map((leg, k) => (
            <span key={k} role="columnheader" title={names[k] || undefined}>
              {names[k] && <b>{names[k]}</b>}
              {leg}
            </span>
          ))}
        </div>
        <div role="rowgroup" style={{ blockSize: most * high }}>
          {rows.map((row) => (
            <div
              key={row}
              role="row"
              aria-rowindex={row + 1}
              data-reads={row === reads || undefined}
              style={{ gridTemplateColumns: columns, top: row * high }}
            >
              <span role="rowheader">{hex(row, addresses)}</span>
              <span {...cell(row, 0)}>{hex(words[row] ?? 0, long)}</span>
              {legs.map((_, k) => (
                <span
                  key={k}
                  {...cell(row, k + 1)}
                  data-on={bit(words[row] ?? 0, k + 1) === 1 || undefined}
                  onClick={() => set(row, k + 1, !bit(words[row] ?? 0, k + 1))}
                >
                  {bit(words[row] ?? 0, k + 1)}
                </span>
              ))}
            </div>
          ))}
        </div>
      </div>
      <p className="hint under">{t(texts.wordsHint)}</p>
      {now?.words.some((w, i) => w !== (words[i] ?? 0)) && (
        <details>
          <summary>{t(texts.wordsNow)}</summary>
          <pre>
            {now.words
              .map((w, i) => `${hex(i, addresses)}: ${hex(w, long)}`)
              .join("\n")}
          </pre>
        </details>
      )}
    </fieldset>
  );
}

/** Brings a row into sight without moving anything else on the page. */
function show(box: RefObject<HTMLDivElement | null>, row: number) {
  const own = box.current;
  if (!own) return;
  const room = shown * high;
  if (row * high < own.scrollTop) own.scrollTop = row * high;
  else if ((row + 1) * high > own.scrollTop + room)
    own.scrollTop = (row + 1) * high - room;
}

/**
 * Words out of a report or a spreadsheet, one in a line. All of them have
 * either every bit or are numbers with the base 16.
 */
function read(text: string, width: number): number[] | null {
  const lines = text.replace(/[^\S\n]/g, "").split("\n");
  while (lines.length && !lines[lines.length - 1]) lines.pop();
  const base = lines.every((l) => /^[01]*$/.test(l) && (!l || l.length > Math.ceil(width / 4))) ? 2 : 16; // prettier-ignore
  const words = lines.map((l) => (/^[0-9a-f]*$/i.test(l) ? parseInt(l || "0", base) : NaN)); // prettier-ignore
  return words.every((w) => w < 2 ** width) ? words : null;
}

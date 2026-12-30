import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { flushSync } from "react-dom";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { Contents } from "./Contents";
import { flip, namesAt, rename } from "./doc";
import { keyOf, known, titleOf, whole } from "./families";
import type { Place } from "./Desk";
import { resized } from "./parts";
import { neat, type Memory, type Run } from "./run";
import {
  circled,
  count,
  ends,
  folded,
  from,
  legible,
  nothing,
  same,
  type Board,
  type Choice,
  type Item,
  type Name,
  type Parts,
  type Point,
  type Setting,
  type Shape,
} from "./sheet";
import { Stepper } from "./Stepper";
import { delayNames, termsHint, texts } from "./words";

/** So many legs still stand in the bar one beside another, after its sizes. */
const few = (sizes: number) => (sizes > 1 ? 4 : 7);

/**
 * What can be changed in the chosen part of the drawing: one bar at the bottom,
 * and a card for the long contents of a memory.
 */
export function Inspector({
  board,
  parts,
  chosen,
  run,
  place,
  onChange,
  onRemove,
  onDone,
  onGraph,
}: {
  board: Board;
  parts: Parts;
  chosen: Choice;
  run: Run | null;
  place: Place;
  onChange: (next: Board, chosen?: Choice) => void;
  onRemove: () => void;
  /** The name is typed. With `stop` the person wants no more of them. */
  onDone: (stop: boolean) => void;
  /** The automaton with this key is to become a graph of the project. */
  onGraph?: (element: number) => void;
}) {
  const { t } = useSpeech();
  const all = count(chosen);
  if (!all) return null;
  const drop = (
    <button
      type="button"
      className="icon"
      aria-label={t(texts.remove)}
      title={t(texts.remove)}
      onClick={onRemove}
    >
      <Icon is="bin" />
    </button>
  );
  const { elements } = chosen;
  const [i] = elements;
  const [n] = chosen.names;
  const [w] = chosen.wires;
  const item = all === 1 && i !== undefined ? board.elements.at(i) : undefined;
  // A line and the name on it are one signal.
  const at =
    elements.size || chosen.names.size > 1
      ? undefined
      : n !== undefined
        ? board.names.at(n)?.at
        : w !== undefined && board.wires[w]
          ? from(board.wires[w])
          : undefined;
  if (at) {
    const [is] = namesAt(board, parts, at);
    const { name, shift }: Partial<Name> =
      is === undefined ? { shift: [0, -1] } : board.names[is];
    return (
      <Here name={t(texts.chosen)} {...{ at, shift, place }}>
        <SignalName
          key={`${at}`}
          value={name ?? ""}
          onChange={(to) => {
            const next = rename(board, parts, at, to);
            if (!to && n !== undefined) onChange(next, nothing);
            else onChange(next);
          }}
          onDone={onDone}
        />
        {drop}
      </Here>
    );
  }
  if (!item)
    return (
      <Bar name={t(texts.chosen)}>
        <strong>
          {t(elements.size ? texts.chosenElements : texts.chosenSignals)}:{" "}
          {elements.size || chosen.names.size}
        </strong>
        {drop}
      </Bar>
    );
  return (
    <Element
      key={i}
      board={board}
      parts={parts}
      i={i}
      item={item}
      now={run?.memories.find((m) => m.element === i)}
      onChange={onChange}
    >
      <Note board={board} part={item.part} />
      {onGraph && folded(board, item.part) && (
        <button type="button" className="bar-word" onClick={() => onGraph(i)}>
          {t(texts.changeGraph)}
        </button>
      )}
      {drop}
    </Element>
  );
}

/** What the author of an element says of it. */
function Note({ board, part }: { board: Board; part: string }) {
  const { note } = board.library.find((o) => o.key === part) ?? {};
  if (!note) return null;
  return (
    <span className="bar-note" title={note}>
      {note}
    </span>
  );
}

/**
 * Over the name of a signal on the sheet, as large as the sheet shows it. The
 * side of the drawing keeps the digit, so all else goes to the other one.
 */
function Here({
  name,
  at: [x, y],
  shift: [right, down] = [0, 0],
  place,
  children,
}: {
  name: string;
  at: Point;
  shift?: Point;
  place: Place;
  children: ReactNode;
}) {
  const side = down === 0 ? Math.sign(right) : 0;
  const at = place(side ? [x, y] : [x + right, y + down]);
  return (
    <div
      className="placing here"
      role="group"
      aria-label={name}
      data-side={side}
      style={{
        insetInlineStart: at.x + side * 21 * at.zoom,
        insetBlockStart: at.y,
        fontSize: Math.max(12.5, 12.5 * at.zoom),
      }}
    >
      {children}
    </div>
  );
}

/** One line over the lower edge of the sheet. */
export const Bar = ({
  name,
  over,
  children,
}: {
  name: string;
  /** What is open over the line. */
  over?: ReactNode;
  children: ReactNode;
}) => (
  <div className="placing" role="group" aria-label={name}>
    {over && <div className="bar-row">{over}</div>}
    <div className="bar-line">{children}</div>
  </div>
);

/** A RAM that nobody has written holds ones, and a ROM zeros. */
const unwritten = ({ ones, words = 0, width = 1 }: Setting): number[] =>
  ones ? Array.from({ length: words }, () => 2 ** width - 1) : [];

/** Elements with a clock, with words or with terms have a card. */
export const hasCard = ({ waves = 0, words, outputs }: Setting) =>
  waves > 0 || words !== undefined || outputs !== undefined;
/** The widest card with its margin. */
export const cardRoom = 354;

/**
 * What does not fit into the bar. It stands at the right, unless it would
 * cover the element that it speaks of or the names at its legs.
 */
function Card({
  name,
  beside,
  children,
}: {
  name: string;
  /** Numbers of these names. */
  beside: number[];
  children: ReactNode;
}) {
  const card = useRef<HTMLElement>(null);
  const names = useRef(beside);
  useLayoutEffect(() => {
    const own = card.current;
    const desk = own?.parentElement;
    if (!own || !desk) return;
    const parts = [
      desk.querySelector(".part[data-chosen]"),
      ...names.current.map((n) =>
        desk.querySelector(`[data-name="${n}"]`)?.closest(".signal"),
      ),
    ].flatMap((e) => (e ? [e.getBoundingClientRect()] : []));
    const here = own.getBoundingClientRect();
    const sheet = desk.getBoundingClientRect();
    /** How much of them a card hides that begins there. */
    const hidden = (x: number) =>
      parts
        .filter((p) => p.top < here.bottom && p.bottom > here.top)
        .map((p) => Math.min(x + here.width, p.right) - Math.max(x, p.left))
        .reduce((sum, n) => sum + Math.max(0, n), 0);
    const right = hidden(sheet.right - 12 - here.width);
    const left = hidden(sheet.left + 12);
    own.toggleAttribute("data-left", left < right);
  }, []);
  // The bar below may have two rows, and the card scrolls sooner then.
  useLayoutEffect(() => {
    const own = card.current;
    const bar = own?.parentElement?.querySelector(".placing");
    if (!own || !bar) return;
    const watch = new ResizeObserver(() => {
      const room = bar.getBoundingClientRect().top - own.getBoundingClientRect().top; // prettier-ignore
      own.style.maxBlockSize = `${Math.max(80, room - 8)}px`;
    });
    watch.observe(bar);
    if (own.parentElement) watch.observe(own.parentElement);
    return () => watch.disconnect();
  }, []);
  return (
    <aside ref={card} className="about" aria-label={name}>
      {children}
    </aside>
  );
}

function SignalName({
  value,
  onChange,
  onDone,
}: {
  value: string;
  onChange: (name: string) => void;
  onDone: (stop: boolean) => void;
}) {
  const { t } = useSpeech();
  const [typed, setTyped] = useState(value);
  const [last, setLast] = useState(value);
  if (last !== value) {
    setLast(value);
    setTyped(value);
  }
  const save = () => {
    const to = typed.trim();
    if (to !== value) onChange(to);
  };
  return (
    <input
      aria-label={t(texts.name)}
      value={typed}
      style={{
        inlineSize: `${Math.max(value ? 1 : 3, typed.length) * 1.15 + 0.5}ch`,
      }}
      data-empty={!value || undefined}
      maxLength={40}
      placeholder={t(texts.nameHint)}
      spellCheck={false}
      autoComplete="off"
      onChange={(e) => setTyped(e.target.value)}
      onBlur={save}
      onKeyDown={(e) => {
        if (e.key !== "Enter" && e.key !== "Escape") return;
        // The focus goes to the sheet then, and that saves the name.
        const stop = e.key === "Escape";
        if (stop) flushSync(() => setTyped(value));
        e.preventDefault();
        e.stopPropagation();
        onDone(stop);
      }}
    />
  );
}

/** What the drawing calls the legs. Nameless ones are counted on each side. */
function legNames({ left, right, title }: Shape, output: string): string[] {
  // `&` is the sign of a whole group of inputs.
  const inputs = left.map(
    (l, k) => legible(l.label).replace("&", "") || `${k + 1}`,
  );
  const states = title === "T" && right.length === 2 ? ["Q", "¬Q"] : [];
  const word = output.toLowerCase();
  return [
    ...inputs,
    ...right.map(
      (l, k) =>
        legible(l.label) ||
        (states[k] ?? (right.length > 1 ? `${word} ${k + 1}` : word)),
    ),
  ];
}

function Element({
  board,
  parts,
  i,
  item,
  now,
  onChange,
  children,
}: {
  board: Board;
  parts: Parts;
  i: number;
  item: Item;
  now?: Memory;
  onChange: (next: Board) => void;
  children: ReactNode;
}) {
  const { t } = useSpeech();
  /** Which of the long rows is open over the bar. */
  const [open, setOpen] = useState<"legs" | "extras" | "delays" | null>(null);
  const part = parts.get(item.part);
  const family = known(item.part);
  const { shape, setting } = part ?? {};
  const put = (next: Partial<Item>) =>
    onChange({
      ...board,
      elements: board.elements.map((e, k) => (k === i ? { ...e, ...next } : e)),
    });
  const turn = (key: string) =>
    void resized(board, parts, i, key).then(onChange, () => null);
  const legs = shape ? legNames(shape, t(texts.output)) : [];
  const title = titleOf(item.part, board.library, t);
  // A button looks like its leg: pressed, it has the circle of the drawing.
  const chips = shape && (
    <span className="chips">
      {[...shape.left, ...shape.right].map((leg, k) => (
        <button
          key={k}
          type="button"
          data-side={k < shape.left.length ? "left" : "right"}
          aria-label={legs[k]}
          aria-pressed={circled(leg, k + 1, item.inverted)}
          onClick={() => onChange(flip(board, i, k + 1))}
        >
          {legs[k].startsWith("¬") ? (
            <span className="not">{legs[k].slice(1)}</span>
          ) : (
            legs[k]
          )}
        </button>
      ))}
    </span>
  );
  const all = family?.family.extras ?? [];
  const extras = family && (
    <span className="extras">
      {all.map(({ leg, for: hint }) => {
        const has = family.legs.includes(leg);
        return (
          <button
            key={leg}
            type="button"
            aria-label={`${legible(leg)}: ${t(hint).toLowerCase()}`}
            title={t(hint)}
            aria-pressed={has}
            onClick={() => {
              const next = all.map((x) => x.leg).filter((x) => (x === leg ? !has : family.legs.includes(x))); // prettier-ignore
              turn(keyOf(family.family, family.sizes, next));
            }}
          >
            {legible(leg)}
          </button>
        );
      })}
    </span>
  );
  const long = legs.length > few(family?.sizes.length ?? 0);
  const names = setting?.delays ?? [];
  const delays = names.map((d, k) => (
    <label key={d} className="bar-part">
      {t(delayNames[d] ?? d)}
      <Amount
        name={t(delayNames[d] ?? d)}
        value={item.delays?.[k] ?? 1}
        onChange={(v) => {
          const next = names.map((_, j) => (j === k ? v : (item.delays?.[j] ?? 1))); // prettier-ignore
          put({ delays: next.every((x) => x === 1) ? undefined : next });
        }}
      />
    </label>
  ));
  const waves = setting?.waves ?? 0;
  const places = shape ? ends(shape, item.at) : [];
  const beside = board.names.flatMap((n, k) =>
    places.some((p) => same(p, n.at)) ? [k] : [],
  );
  const more = (which: "legs" | "extras" | "delays", label: string) => (
    <button
      type="button"
      className="bar-more"
      aria-expanded={open === which}
      onClick={() => setOpen(open === which ? null : which)}
    >
      {label}
      <Icon is="opens" />
    </button>
  );
  return (
    <>
      <Bar
        name={title}
        over={
          (open === "legs" && long && chips) ||
          (open === "extras" && all.length > 1 && extras) ||
          (open === "delays" && delays.length > 1 && delays)
        }
      >
        <strong>
          {family && family.sizes.length ? whole(t(family.family.name)) : title}
        </strong>
        {family?.family.sizes.map((s, k) => (
          <span key={k} className="bar-part">
            {t(s.name)}
            <Stepper
              size={s}
              name={t(s.name)}
              value={family.sizes[k]}
              onChange={(n) => {
                const next = family.sizes.map((v, j) => (j === k ? n : v));
                turn(keyOf(family.family, next, family.legs));
              }}
            />
          </span>
        ))}
        {all.length > 1
          ? more("extras", t(texts.pins))
          : all.length > 0 && extras}
        {long
          ? more("legs", t(texts.inverted))
          : legs.length > 0 && (
              <span
                className="bar-part"
                role="group"
                aria-label={t(texts.inverted)}
              >
                {t(texts.inverted)}
                {chips}
              </span>
            )}
        {delays.length > 1 ? more("delays", t(texts.delays)) : delays}
        {children}
      </Bar>
      {setting && hasCard(setting) && (
        <Card key={item.part} name={title} beside={beside}>
          {waves > 0 && (
            <fieldset>
              <legend>{t(texts.waves)}</legend>
              <table>
                <thead>
                  <tr>
                    {[texts.output, ...waveNames].map((n, j) => (
                      <th key={j}>{t(n).toLowerCase()}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {Array.from({ length: waves }, (_, k) => (
                    <tr key={k}>
                      <th>{k + 1}</th>
                      {waveNames.map((_, j) => (
                        <td key={j}>
                          <Wave
                            {...{ item, outputs: waves, of: k, is: j }}
                            onChange={put}
                          />
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </fieldset>
          )}
          {setting.words !== undefined && (
            <Contents
              words={item.words?.length ? item.words : unwritten(setting)}
              now={now}
              most={setting.words}
              width={setting.width ?? 1}
              legs={legs.slice(-(setting.width ?? 1))}
              // Zeros are something else than a RAM that nobody has written.
              onChange={(words) =>
                put({ words: setting.ones && !words.length ? [0] : words })
              }
            />
          )}
          {setting.outputs !== undefined && (
            <Terms
              item={item}
              inputs={setting.inputs ?? 1}
              outputs={setting.outputs}
              legs={legs}
              onChange={put}
            />
          )}
        </Card>
      )}
    </>
  );
}

export function Amount({
  name,
  value,
  onChange,
}: {
  name: string;
  value: number;
  onChange: (value: number) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  const read = (s: string) => Number(s.replace(",", "."));
  return (
    <input
      inputMode="decimal"
      aria-label={name}
      value={typed ?? String(neat(value))}
      aria-invalid={typed !== null || undefined}
      onChange={(e) => {
        const n = read(e.target.value);
        const good = e.target.value.trim() && n >= 0 && n <= 1e4;
        // `2.` is on its way to `2.5`.
        setTyped(good && String(n) === e.target.value ? null : e.target.value);
        if (good) onChange(n);
      }}
      onBlur={() => setTyped(null)}
    />
  );
}

const waveNames = [texts.low, texts.high, texts.phase];

/** One of the three numbers of one output of a clock. */
function Wave({
  item,
  outputs,
  of,
  is,
  onChange,
}: {
  item: Item;
  outputs: number;
  of: number;
  /** Its place in `waveNames`. */
  is: number;
  onChange: (next: Partial<Item>) => void;
}) {
  const { t } = useSpeech();
  const now = Array.from(
    { length: outputs },
    (_, k): [number, number, number] =>
      item.waves?.[k] ?? [1, 1, (outputs - 1 - k) % 2],
  );
  return (
    <Amount
      name={`${t(texts.output)} ${of + 1}: ${t(waveNames[is])}`}
      value={now[of][is]}
      onChange={(v) =>
        onChange({
          waves: now.map((w, x) =>
            x === of ? (w.map((y, z) => (z === is ? v : y)) as typeof w) : w,
          ),
        })
      }
    />
  );
}

/** Text that a person writes line by line. Wrong lines are not taken over. */
function Lines({
  label,
  hint,
  value,
  check,
  onChange,
}: {
  label: string;
  hint: string;
  value: string;
  check: (line: string, at: number) => boolean;
  /** Says how the element writes these lines down. */
  onChange: (lines: string[]) => string;
}) {
  const { t } = useSpeech();
  const [typed, setTyped] = useState(value);
  const own = useRef(value);
  useEffect(() => {
    // Someone else has changed it: an undo or another base of numbers.
    if (value !== own.current) setTyped(value);
    own.current = value;
  }, [value]);
  const linesOf = (text: string) => text.split("\n").map((l) => l.trim());
  const lines = linesOf(typed);
  const wrong = lines.findIndex((l, i) => l && !check(l, i));
  return (
    <>
      <textarea
        aria-label={label}
        rows={Math.min(9, Math.max(3, lines.length + 1))}
        value={typed}
        spellCheck={false}
        aria-invalid={wrong >= 0 || undefined}
        onChange={(e) => {
          setTyped(e.target.value);
          const next = linesOf(e.target.value);
          if (next.some((l, i) => l && !check(l, i))) return;
          while (next.length && !next[next.length - 1]) next.pop();
          own.current = onChange(next);
        }}
        // `11` stays as it is under the fingers, and then becomes `0011`.
        onBlur={() => {
          if (wrong < 0) setTyped(value);
        }}
      />
      <p className={wrong >= 0 ? "hint bad" : "hint"}>
        {wrong >= 0 ? `${t(texts.wrongLine)} ${wrong + 1}.` : hint}
      </p>
    </>
  );
}

function Terms({
  item,
  inputs,
  outputs,
  legs,
  onChange,
}: {
  item: Item;
  inputs: number;
  outputs: number;
  /** Names of the legs: a character of a term stands for each of them. */
  legs: string[];
  onChange: (next: Partial<Item>) => void;
}) {
  const { t } = useSpeech();
  const { rows, inverted } = item.products ?? { rows: [], inverted: "" };
  const good = new RegExp(`^[01-]{${inputs}} [01i]{${outputs}}$`);
  const clean = (l: string) => l.replace(/[‑–—−]/g, "-").replace(/\s+/, " ");
  // Signs that keep the example in one line of the hint.
  const line = `${"1‑0‑".repeat(inputs).slice(0, inputs)}\u00A0${"1".padEnd(outputs, "0")}`;
  return (
    <fieldset>
      <legend>
        {t(texts.products)}, {inputs} × {outputs}
      </legend>
      <p className="hint">
        {legs.slice(0, inputs).join(" ")} | {legs.slice(-outputs).join(" ")}
      </p>
      <Lines
        label={t(texts.products)}
        hint={t(termsHint(line))}
        value={rows.join("\n")}
        check={(l) => good.test(clean(l))}
        onChange={(lines) => {
          const next = lines.filter(Boolean).map(clean);
          onChange({ products: { rows: next, inverted } });
          return next.join("\n");
        }}
      />
    </fieldset>
  );
}

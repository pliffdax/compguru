import { useEffect, useId, useMemo, useState } from "react";
import { explain, Problem, useSpeech, type Board } from "../board";
import { GraphChoice as Choice } from "../graph";
import { Answer } from "./Answer";
import {
  both,
  plugins,
  type Field,
  type Library,
  type Reply,
  type Tool as Plugin,
  type Value,
} from "./api";
import { texts } from "./words";

export type Values = Record<string, Value>;

/** The person may still be typing. */
const pause = 150;
/** So long nobody wonders where the answer is. */
const soon = 600;

const usual = ({ is }: Field): Value =>
  "text" in is
    ? is.text.value
    : "number" in is
      ? is.number.value
      : "choice" in is
        ? is.choice.value
        : is.switch.value;

/** Whether the core would take it. A new version may have other fields. */
const fits = ({ is }: Field, value: Value | undefined): value is Value => {
  if ("text" in is) return typeof value === "string";
  if ("choice" in is) return is.choice.options.some((o) => o.value === value);
  if ("switch" in is) return typeof value === "boolean";
  const { min, max } = is.number;
  return Number.isInteger(value) && Number(value) >= min && Number(value) <= max; // prettier-ignore
};

/** The fields of a plugin, and its answer to them as soon as they are filled. */
export function Tool({
  library,
  tool,
  values,
  onValues,
  onCircuit,
}: {
  library: Library;
  tool: Plugin;
  /** What the person has changed. */
  values: Values;
  onValues: (values: Values) => void;
  onCircuit: (name: string, board: Board) => void;
}) {
  const { t, language } = useSpeech();
  /** What was said, and to which fields. */
  const [last, setLast] = useState<{ to: Values; is: Reply | string } | null>(null); // prettier-ignore
  const [busy, setBusy] = useState(false);
  const filled = useMemo(
    () =>
      Object.fromEntries(
        tool.fields.map((f) => [f.id, values[f.id] ?? usual(f)]),
      ),
    [tool, values],
  );
  const wrong = tool.fields.filter((f) => !fits(f, filled[f.id]));
  const ready = !wrong.length;
  useEffect(() => {
    if (!ready) return;
    const stop = new AbortController();
    const ask = setTimeout(() => {
      plugins
        .ask(library.id, tool.id, language, filled, stop.signal)
        .catch((e: unknown) => {
          const { code, field } = e instanceof Problem ? e : new Problem("fault"); // prettier-ignore
          return explain(code, field, t);
        })
        .then((is) => {
          if (stop.signal.aborted) return;
          clearTimeout(slow);
          setBusy(false);
          setLast({ to: filled, is });
        });
    }, pause);
    const slow = setTimeout(() => setBusy(true), pause + soon);
    return () => {
      clearTimeout(ask);
      clearTimeout(slow);
      // The plugin is stopped, and does not go on for nobody.
      stop.abort();
    };
  }, [library, tool, language, filled, ready, t]);
  const reply = last?.is;
  const old = last?.to !== filled;
  const trouble = reply && typeof reply === "object" && "trouble" in reply ? reply.trouble : null; // prettier-ignore
  return (
    <>
      <div className="fields">
        {tool.fields.map((f) => (
          <Input
            key={f.id}
            field={f}
            value={filled[f.id]}
            wrong={wrong.includes(f) || (!old && trouble?.field === f.id)}
            onChange={(value) => onValues({ ...values, [f.id]: value })}
          />
        ))}
      </div>
      {busy && ready && (
        <p className="hint" role="status">
          {t(texts.busy)}
        </p>
      )}
      {/* It cannot be used any more as soon as the fields say something else. */}
      <div
        className="answer"
        inert={old}
        data-old={busy || !ready || undefined}
      >
        {typeof reply === "string" && (
          <p className="warning" role="alert">
            {reply}
          </p>
        )}
        {trouble && (
          <p className="warning" role="alert">
            {trouble.text}
          </p>
        )}
        {reply && typeof reply === "object" && "show" in reply && (
          <Answer parts={reply.show} onCircuit={onCircuit} />
        )}
      </div>
    </>
  );
}

function Input({
  field: { name, hint, is },
  value,
  wrong,
  onChange,
}: {
  field: Field;
  value: Value;
  wrong: boolean;
  onChange: (value: Value) => void;
}) {
  const { t } = useSpeech();
  const id = useId();
  const own = {
    id,
    "aria-invalid": wrong || undefined,
    "aria-describedby": hint && `${id}-hint`,
  };
  const word = t(both(name));
  const range =
    "number" in is
      ? t(texts.range).replace("%", `${is.number.min}`).replace("#", `${is.number.max}`) // prettier-ignore
      : undefined;
  return (
    <div className="field">
      {"choice" in is && is.choice.options.length <= 4 ? (
        <span>{word}</span>
      ) : (
        <label htmlFor={id}>{word}</label>
      )}
      {"text" in is &&
        (is.text.long ? (
          <textarea
            {...own}
            rows={5}
            value={String(value)}
            onChange={(e) => onChange(e.target.value)}
          />
        ) : (
          <input
            {...own}
            value={String(value)}
            spellCheck={false}
            onChange={(e) => onChange(e.target.value)}
          />
        ))}
      {"number" in is && (
        <input
          {...own}
          type="number"
          min={is.number.min}
          max={is.number.max}
          title={range}
          // While it is empty there is no number.
          value={value === "" ? "" : Number(value)}
          onChange={(e) =>
            onChange(e.target.value === "" ? "" : Number(e.target.value))
          }
        />
      )}
      {"choice" in is &&
        (is.choice.options.length <= 4 ? (
          <Choice
            name={word}
            all={is.choice.options.map((o) => [o.value, t(both(o.name))])}
            now={String(value)}
            onChoose={onChange}
          />
        ) : (
          <select
            {...own}
            value={String(value)}
            onChange={(e) => onChange(e.target.value)}
          >
            {is.choice.options.map((o) => (
              <option key={o.value} value={o.value}>
                {t(both(o.name))}
              </option>
            ))}
          </select>
        ))}
      {"switch" in is && (
        <input
          {...own}
          type="checkbox"
          checked={value === true}
          onChange={(e) => onChange(e.target.checked)}
        />
      )}
      {wrong && range && <small className="warning">{range}</small>}
      {hint && (
        <small id={`${id}-hint`} className="hint">
          {t(both(hint))}
        </small>
      )}
    </div>
  );
}

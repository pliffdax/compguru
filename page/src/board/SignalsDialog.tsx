import { useId, useRef, useState } from "react";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { useModal } from "../lib/modal";
import { Symbol } from "../lib/Symbol";
import { likely, wordOf } from "./bus";
import { texts } from "./words";

/** The signals of a word, if all of them are there. */
function joins(name: string, all: string[]): string[] | null {
  const parts = all.includes(name) ? null : wordOf(name);
  return parts?.every((p) => all.includes(p)) ? parts : null;
}

/** Which signals to show and in what order. */
export function SignalsDialog({
  all,
  shown,
  title,
  onChange,
  onClose,
}: {
  all: string[];
  /** Nothing means all of them. */
  shown: string[];
  title: string;
  onChange: (names: string[]) => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const heading = useId();
  const dialog = useModal();
  const [rows, setRows] = useState(() => {
    const known = shown.filter((n) => all.includes(n) || joins(n, all));
    const rest = all.filter((n) => !known.includes(n));
    return [
      ...known.map((name) => ({ name, on: true })),
      ...rest.map((name) => ({ name, on: !shown.length })),
    ];
  });
  const word = useRef<HTMLInputElement>(null);
  const [wrong, setWrong] = useState(false);
  /** The person writes the word, and does not take one that is offered. */
  const [own, setOwn] = useState(false);
  /** A word takes the place of its signals, which stay in the list. */
  const add = (text: string) => {
    const name = text.trim();
    const parts = joins(name, all);
    setWrong(!parts);
    if (!parts || rows.some((r) => r.name === name)) return;
    const at = rows.findIndex((r) => parts.includes(r.name));
    const next = rows.map((r) => (parts.includes(r.name) ? { ...r, on: false } : r)); // prettier-ignore
    next.splice(at, 0, { name, on: true });
    setRows(next);
    if (word.current) word.current.value = "";
  };
  const ideas = likely(all).filter((n) => rows.every((r) => r.name !== n));
  const swap = (i: number, by: number) => {
    const next = [...rows];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    setRows(next);
  };
  return (
    <dialog
      ref={dialog}
      className="ask which"
      aria-labelledby={heading}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          // What is still in the field is meant as well.
          if (word.current?.value.trim()) {
            add(word.current.value);
            return;
          }
          const names = rows.filter((r) => r.on).map((r) => r.name);
          const usual = names.join("\n") === all.join("\n");
          onChange(usual ? [] : names);
          dialog.current?.close();
        }}
      >
        <h1 id={heading}>{title}</h1>
        {rows.length ? (
          <ol>
            {rows.map((r, i) => (
              <li key={r.name}>
                <label>
                  <input
                    type="checkbox"
                    checked={r.on}
                    onChange={() =>
                      setRows(
                        rows.map((x, k) => (k === i ? { ...x, on: !x.on } : x)),
                      )
                    }
                  />
                  <Symbol name={r.name} />
                </label>
                <button
                  type="button"
                  className="icon"
                  disabled={i === 0}
                  aria-label={`${r.name}: ${t(texts.up)}`}
                  title={t(texts.up)}
                  onClick={() => swap(i, -1)}
                >
                  <Icon is="up" />
                </button>
                <button
                  type="button"
                  className="icon"
                  disabled={i === rows.length - 1}
                  aria-label={`${r.name}: ${t(texts.down)}`}
                  title={t(texts.down)}
                  onClick={() => swap(i, 1)}
                >
                  <Icon is="down" />
                </button>
              </li>
            ))}
          </ol>
        ) : (
          <p className="note">{t(texts.noSignals)}</p>
        )}
        {all.length > 1 && (
          <div className="words">
            <p>
              {t(texts.word)}:
              {ideas.map((n) => (
                <button
                  key={n}
                  type="button"
                  className="link"
                  onClick={() => add(n)}
                >
                  {n}
                </button>
              ))}
              {!own && (
                <button
                  type="button"
                  className="link"
                  onClick={() => setOwn(true)}
                >
                  {t(texts.otherWord)}
                </button>
              )}
            </p>
            {own && (
              <>
                <input
                  ref={word}
                  autoFocus
                  aria-label={t(texts.word)}
                  aria-invalid={wrong || undefined}
                  placeholder="RG[7..0]"
                  maxLength={200}
                  spellCheck={false}
                  autoComplete="off"
                  onKeyDown={(e) => {
                    if (e.key !== "Enter") return;
                    e.preventDefault();
                    add(e.currentTarget.value);
                  }}
                />
                <p className={wrong ? "hint bad" : "hint"}>
                  {t(wrong ? texts.wrongWord : texts.wordHint)}
                </p>
              </>
            )}
          </div>
        )}
        <div className="row">
          <button type="submit" className="button main">
            {t(texts.done)}
          </button>
          <button
            type="button"
            className="button"
            onClick={() => dialog.current?.close()}
          >
            {t(texts.cancel)}
          </button>
        </div>
      </form>
    </dialog>
  );
}

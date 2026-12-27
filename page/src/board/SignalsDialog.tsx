import { useEffect, useId, useRef, useState } from "react";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { Symbol } from "../lib/Symbol";
import { texts } from "./words";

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
  const dialog = useRef<HTMLDialogElement>(null);
  const [rows, setRows] = useState(() => {
    const known = shown.filter((n) => all.includes(n));
    const rest = all.filter((n) => !known.includes(n));
    return [
      ...known.map((name) => ({ name, on: true })),
      ...rest.map((name) => ({ name, on: !shown.length })),
    ];
  });
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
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

import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useSpeech } from "../board";
import { texts } from "./words";

/** A window over the page. It closes with Esc as well. */
export function Dialog({
  title,
  onClose,
  onDone,
  children,
}: {
  title: string;
  onClose: () => void;
  /** Without it there is nothing to confirm. */
  onDone?: () => void;
  children: ReactNode;
}) {
  const { t } = useSpeech();
  const heading = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask"
      aria-labelledby={heading}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onDone?.();
          dialog.current?.close();
        }}
      >
        <h1 id={heading}>{title}</h1>
        {children}
        <div className="row">
          {onDone && <button className="button main">{t(texts.done)}</button>}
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

export function NameDialog({
  name,
  onName,
  onClose,
}: {
  name: string;
  onName: (name: string) => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.select(), []);
  return (
    <Dialog
      title={t(texts.renameTitle)}
      onClose={onClose}
      onDone={() => {
        const next = field.current?.value.trim();
        if (next && next !== name) onName(next);
      }}
    >
      <input
        ref={field}
        aria-label={t(texts.name)}
        defaultValue={name}
        maxLength={100}
      />
    </Dialog>
  );
}

export interface Signal {
  name: string;
  input: boolean;
  /** Whether it is a leg, or would be one by itself. */
  leg: boolean;
}

/** Which signals are legs, and in what order. */
export function LegsDialog({
  signals,
  onLegs,
  onClose,
}: {
  signals: Signal[];
  onLegs: (names: string[]) => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const [rows, setRows] = useState(signals);
  const move = (i: number, by: number) => {
    const next = [...rows];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    setRows(next);
  };
  return (
    <Dialog
      title={t(texts.legsTitle)}
      onClose={onClose}
      onDone={() => onLegs(rows.filter((s) => s.leg).map((s) => s.name))}
    >
      <p className="hint">{t(rows.length ? texts.legsHint : texts.noLegs)}</p>
      <ol className="legs">
        {rows.map((s, i) => (
          <li key={s.name}>
            <label>
              <input
                type="checkbox"
                checked={s.leg}
                onChange={() =>
                  setRows(
                    rows.map((r) => (r === s ? { ...r, leg: !r.leg } : r)),
                  )
                }
              />
              <span aria-hidden>{s.input ? "→" : "←"}</span>
              {s.name}
            </label>
            <button
              type="button"
              className="tool"
              disabled={!i}
              aria-label={`${s.name}: ${t(texts.up)}`}
              onClick={() => move(i, -1)}
            >
              ↑
            </button>
            <button
              type="button"
              className="tool"
              disabled={i === rows.length - 1}
              aria-label={`${s.name}: ${t(texts.down)}`}
              onClick={() => move(i, 1)}
            >
              ↓
            </button>
          </li>
        ))}
      </ol>
    </Dialog>
  );
}

import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useModal, useSpeech } from "../board";
import type { Label, Taken } from "./core";
import { keep, kept } from "./kept";
import { texts } from "./words";

/** A window over the page. It closes with Esc as well. */
export function Dialog({
  title,
  wide,
  act,
  onClose,
  onDone,
  children,
}: {
  title: string;
  /** Names in one column, fields in the next. */
  wide?: boolean;
  /** What the main button does, if it is more than to agree. */
  act?: string;
  onClose: () => void;
  /** Without it there is nothing to confirm. If the answer is `false`, the window
   * stays. */
  onDone?: () => unknown;
  children: ReactNode;
}) {
  const { t } = useSpeech();
  const heading = useId();
  const dialog = useModal();
  return (
    <dialog
      ref={dialog}
      className={wide ? "ask own" : "ask"}
      aria-labelledby={heading}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void Promise.resolve(onDone?.()).then((done) => {
            if (done !== false) dialog.current?.close();
          });
        }}
      >
        <h1 id={heading}>{title}</h1>
        {children}
        <div className="row">
          {onDone && (
            <button className="button main">{act ?? t(texts.done)}</button>
          )}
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

/** What others will read about the project. All of it is there already. */
export function GiveDialog({
  given,
  onGive,
  onClose,
}: {
  given: Label | null;
  /** Says what is wrong, if anything is. */
  onGive: (label: Label) => Promise<string | null>;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const [label, setLabel] = useState<Label>(
    () => given ?? { version: "1.0.0", ...kept("giver", { author: "", licence: "MIT" }) }, // prettier-ignore
  );
  const [wrong, setWrong] = useState<string | null>(null);
  const set = (part: Partial<Label>) => {
    setLabel({ ...label, ...part });
    setWrong(null);
  };
  const licences = new Map([
    ["MIT", t(texts.mit)],
    ["CC0-1.0", t(texts.cc0)],
    ["", t(texts.noLicence)],
  ]);
  if (!licences.has(label.licence)) licences.set(label.licence, label.licence);
  return (
    <Dialog
      title={t(texts.giveTitle)}
      wide
      act={t(texts.give)}
      onClose={onClose}
      onDone={async () => {
        const { author, licence } = label;
        keep("giver", { author, licence });
        const wrong = await onGive(label);
        setWrong(wrong);
        return !wrong;
      }}
    >
      <label>
        {t(texts.version)}
        <input
          value={label.version}
          maxLength={40}
          aria-invalid={wrong ? true : undefined}
          onChange={(e) => set({ version: e.target.value })}
        />
      </label>
      {wrong ? (
        <p className="warning" role="alert">
          {wrong}
        </p>
      ) : (
        given && <p className="hint">{t(texts.versionHint)}</p>
      )}
      <label>
        {t(texts.author)}
        <input
          value={label.author}
          maxLength={200}
          onChange={(e) => set({ author: e.target.value })}
        />
      </label>
      <label>
        {t(texts.licence)}
        <select
          value={label.licence}
          onChange={(e) => set({ licence: e.target.value })}
        >
          {[...licences].map(([id, name]) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
        </select>
      </label>
    </Dialog>
  );
}

export type Offer = Extract<Taken, { done: "offer" }>;

/** What another version of a library changes in the circuits of the person. */
export function UpdateDialog({
  offer: { names, versions, older, changes, fresh },
  onUpdate,
  onClose,
}: {
  offer: Offer;
  onUpdate: () => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const [was, now] = versions.map((v) => v ?? t(texts.noVersion));
  const list = (words: string[]) => words.join(", ");
  return (
    <Dialog
      title={t(texts.updateTitle).replace("%", () => names[0])}
      act={t(texts.update)}
      onClose={onClose}
      onDone={onUpdate}
    >
      {(versions[0] ?? versions[1]) && (
        <p>
          {was} → {now}
        </p>
      )}
      {names[0] !== names[1] && (
        <p>
          «{names[0]}» → «{names[1]}»
        </p>
      )}
      {older && <p className="warning">{t(texts.older)}</p>}
      {changes.length ? (
        <ul className="changes">
          {changes.map((c, i) => (
            <li key={i}>
              <strong>{c.name}</strong>{" "}
              {c.gone
                ? t(texts.elementGone)
                : [
                    c.lost.length && `${t(texts.legsLost)} ${list(c.lost)}`,
                    c.come.length && `${t(texts.legsCome)} ${list(c.come)}`,
                    !c.lost.length && !c.come.length && t(texts.otherwise),
                  ]
                    .filter(Boolean)
                    .join("; ")}
              <small>
                {t(texts.inCircuits)}: {list(c.users)}
              </small>
            </li>
          ))}
        </ul>
      ) : (
        <p>{t(texts.noChange)}</p>
      )}
      {fresh.length > 0 && (
        <p className="hint">
          {t(texts.freshElements)}: {list(fresh)}
        </p>
      )}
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

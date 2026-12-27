import { useEffect, useId, useRef } from "react";
import { useSpeech } from "../lib/language";
import type { Board } from "./sheet";
import { Stepper } from "./Stepper";
import { texts } from "./words";

/** How strictly the circuit is tried. Everything changes at once. */
export function ModelDialog({
  board,
  settle,
  onSettle,
  onChange,
  onClose,
}: {
  board: Board;
  settle: boolean;
  onSettle: (settle: boolean) => void;
  onChange: (next: Board) => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const title = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const number = (key: "spread" | "load", max: number, step?: number) => (
    <div className="setting">
      <span>{t(texts[key])}</span>
      <Stepper
        size={{ name: texts[key], start: 0, min: 0, max, step }}
        name={t(texts[key])}
        value={board[key]}
        onChange={(value) => onChange({ ...board, [key]: value })}
      />
    </div>
  );
  return (
    <dialog
      ref={dialog}
      className="ask model"
      aria-labelledby={title}
      onClose={onClose}
    >
      <form method="dialog">
        <h1 id={title}>{t(texts.modellingTitle)}</h1>
        <label className="setting">
          <span>{t(texts.settle)}</span>
          <input
            type="checkbox"
            checked={settle}
            onChange={(e) => onSettle(e.target.checked)}
          />
        </label>
        <div>
          {number("spread", 90, 5)}
          <p className="hint">{t(texts.spreadHint)}</p>
          {board.spread > 0 && (
            <button
              type="button"
              className="link"
              onClick={() => onChange({ ...board, chance: board.chance + 1 })}
            >
              {t(texts.another)}
            </button>
          )}
        </div>
        <div>
          {number("load", 100)}
          <p className="hint">{t(texts.loadHint)}</p>
        </div>
        <div className="row">
          <button className="button main">{t(texts.done)}</button>
        </div>
      </form>
    </dialog>
  );
}

import { useId } from "react";
import { useSpeech } from "../lib/language";
import { useModal } from "../lib/modal";
import type { Board } from "./sheet";
import { graphTexts } from "../graph";
import { Amount } from "./Inspector";
import { Stepper } from "./Stepper";
import { texts } from "./words";

/** How strictly the circuit is tried. Everything changes at once. */
export function ModelDialog({
  board,
  settle,
  onSettle,
  delays,
  onDelays,
  onChange,
  onClose,
}: {
  board: Board;
  settle: boolean;
  onSettle: (settle: boolean) => void;
  /** Of an automaton: from R to its outputs, and from C to them. */
  delays?: [number, number];
  onDelays: (delays: [number, number]) => void;
  onChange: (next: Board) => void;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const title = useId();
  const dialog = useModal();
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
        {delays && (
          <div role="group" aria-label={t(graphTexts.delays)}>
            {([1, 0] as const).map((k) => {
              const name = t(k ? graphTexts.afterClock : graphTexts.afterReset);
              return (
                <label key={k} className="setting">
                  <span>{name}</span>
                  <Amount
                    name={name}
                    value={delays[k]}
                    onChange={(v) =>
                      onDelays(k ? [delays[0], v] : [v, delays[1]])
                    }
                  />
                </label>
              );
            })}
          </div>
        )}
        <label className="setting">
          <span>{t(texts.settle)}</span>
          <input
            type="checkbox"
            checked={settle}
            onChange={(e) => onSettle(e.target.checked)}
          />
        </label>
        <div>
          <label className="setting">
            <span>{t(texts.instant)}</span>
            <input
              type="checkbox"
              checked={board.instant}
              onChange={(e) =>
                onChange({ ...board, instant: e.target.checked })
              }
            />
          </label>
          <p className="hint">{t(texts.instantHint)}</p>
        </div>
        <div hidden={board.instant}>
          <label className="setting">
            <span>{t(texts.pulses)}</span>
            <input
              type="checkbox"
              checked={board.pulses}
              onChange={(e) => onChange({ ...board, pulses: e.target.checked })}
            />
          </label>
          <p className="hint">{t(texts.pulsesHint)}</p>
        </div>
        <div hidden={board.instant}>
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

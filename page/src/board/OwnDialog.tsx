import { useEffect, useId, useRef, useState } from "react";
import { useSpeech } from "../lib/language";
import { lowered } from "../lib/Symbol";
import { api } from "./api";
import { Figure } from "./Figure";
import type { Board, Circuit, Own } from "./sheet";
import { texts } from "./words";

/** Makes an element out of another circuit. */
export function OwnDialog({
  others,
  onMade,
  onClose,
  onFail,
}: {
  others: Circuit[];
  /** `byKeys` when the window is finished with the keyboard. */
  onMade: (own: Own, byKeys: boolean) => void;
  onClose: () => void;
  onFail: (cause: unknown) => void;
}) {
  const { t } = useSpeech();
  const title = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const byKeys = useRef(false);
  const [from, setFrom] = useState(0);
  const [name, setName] = useState("");
  const [found, setFound] = useState<{
    of: Board;
    signals: { name: string; input: boolean; leg: boolean }[];
  } | null>(null);
  const [made, setMade] = useState<{ of: Board; own: Own } | null>(null);
  const board = others.at(from)?.board ?? null;
  useEffect(() => {
    // The dialog itself would begin with the list of drawings, and what is typed
    // at once would go there.
    field.current?.setAttribute("autofocus", "");
    dialog.current?.showModal();
  }, []);
  useEffect(() => {
    if (!board) return;
    let current = true;
    api.signals(board).then((signals) => {
      if (current) setFound({ of: board, signals });
    }, onFail);
    return () => {
      current = false;
    };
  }, [board, onFail]);
  const signals = found?.of === board ? found?.signals : undefined;
  const legs = signals?.filter((s) => s.leg).map((s) => s.name);
  const wanted = JSON.stringify(legs ?? []);
  useEffect(() => {
    const names = JSON.parse(wanted) as string[];
    if (!board || !names.length) return;
    let current = true;
    api
      .element(board, "own", name.trim() || "F", names)
      .then((own) => current && setMade({ of: board, own }), onFail);
    return () => {
      current = false;
    };
  }, [board, wanted, name, onFail]);
  const own = made && made.of === board && legs?.length ? made.own : null;
  const size = own?.shape.size ?? [4, 4];
  return (
    <dialog
      ref={dialog}
      className="ask own"
      aria-labelledby={title}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (own && name.trim()) onMade(own, byKeys.current);
        }}
      >
        <h1 id={title}>{t(texts.newElement)}</h1>
        {others.length ? (
          <>
            <label>
              <span>{t(texts.from)}</span>
              <select
                value={from}
                onChange={(e) => setFrom(Number(e.target.value))}
              >
                {others.map((o, i) => (
                  <option key={o.id} value={i}>
                    {o.name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              <span>{t(texts.elementName)}</span>
              {/* It keeps its text by itself: a drawing made anew in the very
                  moment of typing would put the old one back. */}
              <input
                defaultValue=""
                maxLength={24}
                ref={field}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
            {signals?.length ? (
              <fieldset>
                <legend>{t(texts.legs)}</legend>
                {signals.map((s, i) => (
                  <label key={s.name}>
                    <input
                      type="checkbox"
                      checked={s.leg}
                      onChange={() =>
                        found &&
                        setFound({
                          ...found,
                          signals: signals.map((x, k) =>
                            k === i ? { ...x, leg: !x.leg } : x,
                          ),
                        })
                      }
                    />
                    {lowered(s.name)}
                  </label>
                ))}
              </fieldset>
            ) : (
              signals && <p className="hint">{t(texts.noLegs)}</p>
            )}
            {own && (
              <svg
                className="drawn"
                width={(size[0] + 4) * 13}
                height={(size[1] + 2) * 13}
                viewBox={`-26 -13 ${(size[0] + 4) * 13} ${(size[1] + 2) * 13}`}
                role="img"
                aria-label={own.name}
              >
                <Figure shape={own.shape} at={[0, 0]} label={own.name} />
              </svg>
            )}
          </>
        ) : (
          <p className="note">{t(texts.noDrawings)}</p>
        )}
        <div className="row">
          {others.length > 0 && (
            <button
              type="submit"
              className="button main"
              disabled={!own || !name.trim()}
              onClick={(e) => (byKeys.current = e.detail === 0)}
            >
              {t(texts.addElement)}
            </button>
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

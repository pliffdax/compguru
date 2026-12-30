import { useEffect, useId, useRef, useState } from "react";
import { cell, Figure, useSpeech, type Shape } from "../board";
import { folderOf, written } from "../lib/folders";
import { Dialog } from "./Dialog";
import {
  dressed,
  faceOf,
  moved,
  placeOf,
  shown,
  sideOf,
  type Face,
  type Look,
  type Row,
} from "./look";
import { texts } from "./words";

/** Free cells around the element: a leg is one cell long. */
const around = 2;

/**
 * How the circuit looks as an element. The legs are moved where they stand, and
 * the core says how the element looks after that.
 */
export function LookDialog({
  name,
  title: first,
  note: said,
  folder: lies,
  folders,
  rows: before,
  onTry,
  onLook,
  onClose,
}: {
  /** What is written on it if nothing else is. */
  name: string;
  title: string;
  /** What the author says of the element. */
  note: string;
  folder: string[];
  /** Those of the other circuits, to choose from. */
  folders: string[];
  rows: Row[];
  onTry: (face: Face) => Promise<Shape>;
  /** Says whether the core has taken it. */
  onLook: (face: Face) => Promise<boolean>;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const [title, setTitle] = useState(first);
  const [note, setNote] = useState(said);
  const [folder, setFolder] = useState(written(lies));
  const list = useId();
  const [rows, setRows] = useState(before);
  const [chosen, setChosen] = useState<string | null>(null);
  const [shape, setShape] = useState<Shape>();
  const [held, setHeld] = useState(false);
  const sheet = useRef<SVGSVGElement>(null);
  useEffect(() => {
    let late = false;
    onTry(faceOf(title, rows)).then(
      (next) => late || setShape(next),
      () => null,
    );
    return () => {
      late = true;
    };
  }, [onTry, title, rows]);

  const row = rows.find((r) => r.leg && r.name === chosen);
  const hidden = rows.filter((r) => !r.leg);
  const dress = (look: Look) => row && setRows(dressed(rows, row.name, look));
  const hide = (leg: string) => {
    setRows(shown(rows, leg, false));
    setChosen(null);
  };
  const [w, h] = shape?.size ?? [0, 0];
  const legs = shape && [
    ...shape.left.map((leg) => ({ ...leg, side: "left" as const })),
    ...shape.right.map((leg) => ({ ...leg, side: "right" as const })),
  ];
  const drag = (e: React.PointerEvent) => {
    const matrix = sheet.current?.getScreenCTM();
    if (!held || !row || !matrix) return;
    const at = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse()); // prettier-ignore
    const side = at.x < (w * cell) / 2 ? "left" : "right";
    const to = Math.max(1, Math.round(at.y / cell));
    const now = placeOf(rows, row.name);
    if (now?.side === side && now.at === to) return;
    const next = moved(rows, row.name, side, to);
    const then = placeOf(next, row.name);
    if (then?.side !== now?.side || then?.at !== now?.at) setRows(next);
  };
  const keys = (e: React.KeyboardEvent, leg: string) => {
    const now = placeOf(rows, leg);
    if (!now) return;
    const to = {
      ArrowUp: [now.side, now.at - 1],
      ArrowDown: [now.side, now.at + 1],
      ArrowLeft: ["left", now.at],
      ArrowRight: ["right", now.at],
    }[e.key] as ["left" | "right", number] | undefined;
    if (to) setRows(moved(rows, leg, ...to));
    else if (e.key === "Delete" || e.key === "Backspace") hide(leg);
    else return;
    e.preventDefault();
  };
  const sign = (is: "circle" | "slash", label: string) => (
    <label>
      <input
        type="checkbox"
        checked={Boolean(row?.look[is])}
        onChange={(e) => dress({ [is]: e.target.checked })}
      />
      {label}
    </label>
  );
  return (
    <Dialog
      title={t(texts.legsTitle)}
      kind="look"
      onClose={onClose}
      onDone={() => onLook(faceOf(title, rows, note, folderOf(folder)))}
    >
      {rows.length === 0 && <p className="hint">{t(texts.noLegs)}</p>}
      <label>
        {t(texts.sign)}
        <input
          value={title}
          placeholder={name}
          maxLength={100}
          onChange={(e) => setTitle(e.target.value)}
        />
      </label>
      {shape && legs && (
        <div className="paper">
          <svg
            ref={sheet}
            className="drawn"
            data-held={held || undefined}
            width={(w + 2 * around) * cell * 1.5}
            height={(h + 1) * cell * 1.5}
            viewBox={[-around, -0.5, w + 2 * around, h + 1].map((n) => n * cell).join(" ")} // prettier-ignore
            onPointerMove={drag}
            onPointerUp={() => setHeld(false)}
            onPointerCancel={() => setHeld(false)}
          >
            <Figure shape={shape} at={[0, 0]} label="" />
            {legs.map((leg) => (
              <g
                key={leg.label}
                className="hold"
                role="button"
                tabIndex={0}
                aria-pressed={leg.label === chosen}
                aria-label={`${leg.label}: ${t(leg.side === "left" ? texts.onLeft : texts.onRight)}, ${leg.row}`}
                onFocus={() => setChosen(leg.label)}
                onKeyDown={(e) => keys(e, leg.label)}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  sheet.current?.setPointerCapture(e.pointerId);
                  setChosen(leg.label);
                  setHeld(true);
                }}
              >
                <rect
                  x={(leg.side === "left" ? -1 : w - shape.column) * cell}
                  y={(leg.row - 0.5) * cell}
                  width={(shape.column + 1) * cell}
                  height={cell}
                />
                {leg.label === chosen && (
                  <path
                    d={`M${(leg.side === "left" ? 0.4 : w - shape.column + 0.4) * cell} ${(leg.row + 0.5) * cell}h${(shape.column - 0.8) * cell}`}
                  />
                )}
              </g>
            ))}
          </svg>
        </div>
      )}
      <div className="chosen">
        {row ? (
          <div role="group" aria-label={row.name}>
            <div className="row">
              <b>{row.name}</b>
              {sign("circle", t(texts.circle))}
              {sign("slash", t(texts.slash))}
              <button
                type="button"
                className="button"
                onClick={() => hide(row.name)}
              >
                {t(texts.hideLeg)}
              </button>
            </div>
            <div className="row">
              <label>
                <input
                  type="checkbox"
                  checked={row.look.line !== undefined}
                  onChange={(e) =>
                    dress({ line: e.target.checked ? "" : undefined })
                  }
                />
                {t(texts.lineAbove)}
              </label>
              {row.look.line !== undefined && (
                <input
                  aria-label={t(texts.group)}
                  placeholder={t(texts.group)}
                  value={row.look.line}
                  maxLength={40}
                  onChange={(e) => dress({ line: e.target.value })}
                />
              )}
            </div>
          </div>
        ) : (
          rows.length > 0 && <p className="hint">{t(texts.legsHint)}</p>
        )}
      </div>
      {hidden.length > 0 && (
        <p className="hidden">
          {t(texts.hiddenLegs)}
          {hidden.map((r) => (
            <button
              key={r.name}
              type="button"
              onClick={() => {
                setRows(shown(rows, r.name, true));
                setChosen(r.name);
              }}
            >
              <span aria-hidden>{sideOf(r) === "left" ? "→ " : "← "}</span>
              {r.name}
            </button>
          ))}
        </p>
      )}
      <label>
        {t(texts.folder)}
        <input
          value={folder}
          list={list}
          maxLength={400}
          onChange={(e) => {
            setFolder(e.target.value);
            // The window stays open then, with all that was done in it.
            const all = folderOf(e.target.value);
            const long = all.length > 8 || all.some((f) => f.length > 100);
            e.target.setCustomValidity(long ? t(texts.folderLong) : "");
          }}
        />
        <datalist id={list}>
          {folders.map((f) => (
            <option key={f} value={f} />
          ))}
        </datalist>
      </label>
      <label>
        {t(texts.note)}
        <textarea
          rows={2}
          value={note}
          maxLength={255}
          onChange={(e) => setNote(e.target.value)}
        />
      </label>
    </Dialog>
  );
}

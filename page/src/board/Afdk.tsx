import { useEffect, useId, useRef } from "react";
import { api, type ForAfdk } from "./api";
import { useSpeech } from "../lib/language";
import type { Words } from "../lib/words";
import { titleOf } from "./families";
import type { Board } from "./sheet";
import { savedFor, texts } from "./words";

/** What to tell the person, or nothing when they closed a file dialog. */
export async function forAfdk(title: string, files: ForAfdk) {
  if (files.library && !(await api.save(title, "afl", files.library)))
    return null;
  if (!(await api.save(title, "afp", files.project))) return null;
  return savedFor(files.library !== null, files.foreign);
}

/** How to save elements that AFDK does not have. */
export function AfdkDialog({
  project,
  board,
  standard,
  title,
  onClose,
  onSaid,
  onFail,
}: {
  project: number;
  board: Board;
  standard: ReadonlySet<string> | null;
  title: string;
  onClose: () => void;
  onSaid: (words: Words) => void;
  onFail: (cause: unknown) => void;
}) {
  const { t } = useSpeech();
  const heading = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const lacking = new Set(
    board.elements
      .filter((e) => !standard?.has(e.part))
      .map((e) => titleOf(e.part, board.library, t)),
  );
  const save = (whole: boolean) => {
    api
      .forAfdk(project, board, whole)
      .then((files) => forAfdk(title, files))
      .then((done) => {
        if (done) onSaid(done);
        dialog.current?.close();
      })
      .catch((e: unknown) => {
        dialog.current?.close();
        onFail(e);
      });
  };
  return (
    <dialog
      ref={dialog}
      className="ask ways"
      aria-labelledby={heading}
      onClose={onClose}
    >
      <h1 id={heading}>{t(texts.lacking)}</h1>
      <p>{[...lacking].join(", ")}</p>
      <button type="button" autoFocus onClick={() => save(false)}>
        <strong>{t(texts.bySplit)}</strong>
        <small>{t(texts.bySplitHint)}</small>
      </button>
      <button type="button" onClick={() => save(true)}>
        <strong>{t(texts.byLibrary)}</strong>
        <small>{t(texts.byLibraryHint)}</small>
      </button>
      <div className="row">
        <button
          type="button"
          className="button"
          onClick={() => dialog.current?.close()}
        >
          {t(texts.cancel)}
        </button>
      </div>
    </dialog>
  );
}

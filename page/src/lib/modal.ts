import { useEffect, useRef, type RefObject } from "react";

/**
 * Opens a dialog over the page. The system gives the focus to its first
 * button, which then looks as if it had to be pressed: only a field gets it
 * here. Enter still confirms.
 */
export function useModal(): RefObject<HTMLDialogElement | null> {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const own = dialog.current;
    if (!own) return;
    own.tabIndex = -1;
    own.showModal();
    const at = document.activeElement;
    const field = at instanceof HTMLInputElement && at.type !== "checkbox";
    if (!field) own.focus();
    const enter = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.target !== own) return;
      e.preventDefault();
      own.querySelector("form")?.requestSubmit();
    };
    own.addEventListener("keydown", enter);
    return () => own.removeEventListener("keydown", enter);
  }, []);
  return dialog;
}

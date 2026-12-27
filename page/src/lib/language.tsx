import { createContext, useContext, useMemo, type ReactNode } from "react";
import { say, type Language, type Words } from "./words";

interface Speech {
  language: Language;
  /** Says a text in the language. A plain string is a symbol. */
  t: (words: Words | string) => string;
}

const Context = createContext<Speech | null>(null);

export function Speaks({
  language,
  children,
}: {
  language: Language;
  children: ReactNode;
}) {
  const value = useMemo<Speech>(
    () => ({
      language,
      t: (words) => (typeof words === "string" ? words : say(words, language)),
    }),
    [language],
  );
  return <Context value={value}>{children}</Context>;
}

export function useSpeech(): Speech {
  const value = useContext(Context);
  if (!value) throw new Error("Speaks is missing");
  return value;
}

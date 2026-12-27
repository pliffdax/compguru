import { useId } from "react";
import { languages, useSpeech } from "../board";
import type { Settings } from "./App";
import { texts } from "./words";

/** The theme and the language: few choices, all of them in sight. */
export function Looks({
  settings,
  onSettings,
}: {
  settings: Settings;
  onSettings: (next: Settings) => void;
}) {
  const { t } = useSpeech();
  const group = useId();
  const row = <T extends string>(
    name: string,
    now: T,
    all: readonly (readonly [T, string])[],
    choose: (value: T) => void,
  ) => (
    <fieldset className="segments">
      <legend className="unseen">{name}</legend>
      {all.map(([value, words]) => (
        <label key={value}>
          <input
            type="radio"
            name={`${group}-${name}`}
            checked={value === now}
            onChange={() => choose(value)}
          />
          <span>{words}</span>
        </label>
      ))}
    </fieldset>
  );
  return (
    <div className="looks">
      {row(
        t(texts.theme),
        settings.theme,
        (["system", "light", "dark"] as const).map(
          (id) => [id, t(texts[id])] as const,
        ),
        (theme) => onSettings({ ...settings, theme }),
      )}
      {row(
        t(texts.language),
        settings.language,
        languages.map((l) => [l.id, l.name] as const),
        (language) => onSettings({ ...settings, language }),
      )}
    </div>
  );
}

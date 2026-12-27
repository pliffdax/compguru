import { useId, type ReactNode } from "react";
import { Icon, languages, useSpeech } from "../board";
import type { Settings } from "./App";
import { texts } from "./words";

/** The theme and the language in one quiet line. */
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
    all: readonly (readonly [T, ReactNode, string?])[],
    choose: (value: T) => void,
  ) => (
    <fieldset className="choice">
      <legend className="unseen">{name}</legend>
      {all.map(([value, shown, title]) => (
        <label key={value} title={title}>
          <input
            type="radio"
            name={`${group}-${name}`}
            aria-label={title}
            checked={value === now}
            onChange={() => choose(value)}
          />
          <span>{shown}</span>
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
          (id) => [id, <Icon key={id} is={id} />, t(texts[id])] as const,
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

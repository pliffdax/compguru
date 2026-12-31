import { useEffect, useState } from "react";
import { useSpeech, type Words } from "../board";
import type { Settings } from "./App";
import { core, type Overview } from "./core";
import { Looks } from "./Looks";
import { Mark } from "./Mark";
import type { Recent, Shell } from "./shell";
import { Version } from "./Version";
import { texts } from "./words";

/** What a window shows while it has no project. */
export function Start({
  shell,
  settings,
  onSettings,
  said,
  onNew,
  onOpen,
  onEnter,
  onExample,
  onPlugins,
}: {
  shell: Shell;
  settings: Settings;
  onSettings: (next: Settings) => void;
  said?: Words | string;
  onNew: () => void;
  onOpen: (path?: string) => void;
  onEnter: (project: number) => void;
  onExample: (key: string) => void;
  onPlugins: () => void;
}) {
  const { t } = useSpeech();
  const [examples, setExamples] = useState<{ key: string; name: string }[]>([]);
  const { language } = settings;
  useEffect(() => {
    let current = true;
    core.examples(language).then(
      (all) => current && setExamples(all),
      () => null,
    );
    return () => {
      current = false;
    };
  }, [language]);
  const [recent, setRecent] = useState<Recent[]>([]);
  /** Work that a program which ended by itself has left. */
  const [left, setLeft] = useState<Overview[]>([]);
  useEffect(() => {
    let current = true;
    const look = () => {
      core.projects().then(
        (all) => current && setLeft(all.filter((p) => p.unsaved)),
        () => null,
      );
      shell.recent().then(
        (all) => current && setRecent(all),
        () => null,
      );
    };
    look();
    const stop = shell.listen(look);
    return () => {
      current = false;
      stop();
    };
  }, [shell]);
  return (
    <main className="begin">
      <div className="entry">
        <h1>Comp Guru</h1>
        <ul className="ways">
          <li>
            <button type="button" onClick={onNew}>
              {t(texts.newProject)}
            </button>
          </li>
          <li>
            <button type="button" onClick={() => onOpen()}>
              {t(texts.open)}
            </button>
          </li>
          <li>
            <button type="button" onClick={onPlugins}>
              {t(texts.pluginsWay)}
            </button>
          </li>
        </ul>
        {said && (
          <p className="warning" role="alert">
            {t(said)}
          </p>
        )}
        {left.length > 0 && (
          <Files
            title={t(texts.openNow)}
            files={left.map((p) => ({
              key: `${p.id}`,
              name: p.name,
              path: p.path,
              open: () => onEnter(p.id),
            }))}
          />
        )}
        {recent.length > 0 && (
          <Files
            title={t(texts.recent)}
            files={recent.map((p) => ({
              key: p.path,
              name: p.name,
              path: p.path,
              open: () => onOpen(p.path),
            }))}
          />
        )}
        {examples.length > 0 && (
          <section>
            <h2>{t(texts.examples)}</h2>
            <ul className="row-of">
              {examples.map(({ key, name }) => (
                <li key={key}>
                  <button type="button" onClick={() => onExample(key)}>
                    {name}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
        <Looks settings={settings} onSettings={onSettings} />
        <Version shell={shell} />
      </div>
      <Mark />
    </main>
  );
}

function Files({
  title,
  files,
}: {
  title: string;
  files: { key: string; name: string; path: string | null; open: () => void }[];
}) {
  return (
    <section>
      <h2>{title}</h2>
      <ul>
        {files.map(({ key, name, path, open }) => (
          <li key={key}>
            <button type="button" title={path ?? undefined} onClick={open}>
              {name}
              <small>{path?.split(/[\\/]/).slice(-2, -1)}</small>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

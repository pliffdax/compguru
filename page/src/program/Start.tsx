import { useEffect, useState } from "react";
import { Icon, useSpeech, type Words } from "../board";
import type { Settings } from "./App";
import { core, type Overview } from "./core";
import { Looks } from "./Looks";
import { Mark } from "./Mark";
import type { Recent, Shell } from "./shell";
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
}: {
  shell: Shell;
  settings: Settings;
  onSettings: (next: Settings) => void;
  said?: Words | string;
  onNew: () => void;
  onOpen: (path?: string) => void;
  onEnter: (project: number) => void;
}) {
  const { t } = useSpeech();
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
        <h1>CompGuru</h1>
        <ul>
          <li>
            <button type="button" onClick={onNew}>
              <Icon is="plus" />
              {t(texts.newProject)}
            </button>
          </li>
          <li>
            <button type="button" onClick={() => onOpen()}>
              <Icon is="doc" />
              {t(texts.open)}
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
        <Looks settings={settings} onSettings={onSettings} />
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

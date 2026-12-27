import { useEffect, useState } from "react";
import { useSpeech } from "../board";
import { core } from "./core";
import type { Shell } from "./shell";
import { texts } from "./words";

const releases = "https://api.github.com/repos/pliffdax/compguru/releases";

/** The names of the releases. This is all that the program asks the net for. */
async function names(): Promise<string[]> {
  const answer = await fetch(releases, {
    cache: "no-store",
    credentials: "omit",
    referrerPolicy: "no-referrer",
    signal: AbortSignal.timeout(10_000),
  });
  if (!answer.ok) throw new Error(`${answer.status}`);
  const all = (await answer.json()) as { tag_name?: unknown }[];
  return all.map((r) => String(r.tag_name));
}

/** Which version this is, and whether there is a newer one, if asked. */
export function Version({ shell }: { shell: Shell }) {
  const { t } = useSpeech();
  const [version, setVersion] = useState("");
  /** Nothing was asked yet, or what came of it. */
  const [now, setNow] = useState<
    null | "looking" | "newest" | "noAnswer" | { newer: string }
  >(null);
  useEffect(() => {
    let current = true;
    core.newer([]).then(
      (own) => current && setVersion(own.version),
      () => null,
    );
    return () => {
      current = false;
    };
  }, []);
  const look = () => {
    setNow("looking");
    names()
      .then((all) => core.newer(all))
      .then(
        ({ newer }) => setNow(newer ? { newer } : "newest"),
        () => setNow("noAnswer"),
      );
  };
  if (!version) return null;
  return (
    <p className="version" role="status">
      {t(texts.version)} {version}
      {": "}
      {now === "looking" || now === "newest" ? (
        t(texts[now])
      ) : now === null || now === "noAnswer" ? (
        <>
          {now && `${t(texts.noAnswer)}, `}
          <button type="button" onClick={look}>
            {t(texts.checkNewer)}
          </button>
        </>
      ) : (
        <button
          type="button"
          onClick={() => void shell.downloads().catch(() => null)}
        >
          {t(texts.getNewer)} {now.newer}
        </button>
      )}
    </p>
  );
}

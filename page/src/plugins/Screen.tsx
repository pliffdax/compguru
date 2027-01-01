import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { explain, Problem, program, useNow, useSpeech, type Words } from "../board"; // prettier-ignore
import { both, plugins, type Made, type Tool } from "./api";
import { bridge, type Seen } from "./bridge";
import { texts } from "./words";

/** A page may load itself anew, but not without an end. */
const beginnings = 20;
/** Until then the page has to say that it is there. */
const patience = 8000;

/** What the trouble of a tool is for its page. */
class Trouble extends Error {
  constructor(
    text: string,
    readonly field?: string,
  ) {
    super(text);
  }
}

/** One after another, and only the last of those that come meanwhile. */
function latest(act: (text: string) => Promise<unknown>) {
  let next: string | null = null;
  let busy = false;
  return async (text: string) => {
    next = text;
    if (busy) return;
    busy = true;
    while (next !== null) {
      const now: string = next;
      next = null;
      // It is only a convenience.
      await act(now).catch(() => null);
    }
    busy = false;
  };
}

/** A window with the page of a plugin, which is in a frame and can reach nothing. */
export function Screen({
  address,
  frame,
  theme,
  news,
  show,
  give,
}: {
  /** `LIBRARY/PLUGIN` */
  address: string;
  frame: (library: string, plugin: string) => string;
  theme: Seen["theme"];
  /** Another number when another window may have changed something. */
  news: number;
  show: (title: string) => void;
  /** Gives the name of the project that has it now, or null if there is none. */
  give: (made: Made) => Promise<string | null>;
}) {
  const { t, language } = useSpeech();
  const [library, plugin] = address.split("/");
  const [found, setFound] = useState<Tool | null>();
  const [said, setSaid] = useState<Words | string>();
  /** The mark of the page that has begun. Until then the frame would be a white one. */
  const [begun, setBegun] = useState<string>();
  const box = useRef<HTMLIFrameElement>(null);
  const line = useRef<ReturnType<typeof bridge>>(null);
  const explained = useCallback(
    (e: unknown) => {
      if (e instanceof Trouble) return { text: e.message, field: e.field };
      const { code, field } = (e ?? {}) as { code?: string; field?: string };
      return { text: explain(code ?? "fault", field ?? "", t), code, field };
    },
    [t],
  );

  useEffect(() => {
    let gone = false;
    plugins.list().then(
      ({ libraries }) => {
        if (gone) return;
        const own = libraries.find((l) => l.id === library);
        const tool = own?.plugins.find((p) => p.id === plugin && p.page);
        setFound(tool ?? null);
      },
      (e: unknown) => setSaid(explained(e).text),
    );
    // Of two answers the later question counts, and not the later answer.
    return () => {
      gone = true;
    };
  }, [library, plugin, news, explained]);
  const name = found && t(both(found.name));
  useEffect(() => {
    if (name) show(name);
  }, [name, show]);

  const now = useNow({ language, theme, explained });
  const mark = found?.page;
  // Before the frame is there: its page may come at once, and says only once that it has.
  useLayoutEffect(() => {
    if (!mark) return;
    const late = setTimeout(() => setSaid(texts.silent), patience);
    let gone = false;
    let count = 0;
    let busy = false;
    /** It is read once, and from then on it is known here. */
    let kept: Promise<string | null> | undefined;
    const write = latest((text) => plugins.keep(library, plugin, text));
    const keep = (text: string) => {
      kept = Promise.resolve(text);
      void write(text);
    };
    const hello = async ({ source, data }: MessageEvent) => {
      const own = box.current?.contentWindow;
      if (!own || source !== own || data !== "compguru") return;
      if (busy || count === beginnings) return;
      count++;
      busy = true;
      clearTimeout(late);
      kept ??= plugins.kept(library, plugin).catch(() => null);
      const text = await kept;
      busy = false;
      if (gone || own !== box.current?.contentWindow) return;
      line.current?.end();
      // What was said was about the page before.
      setSaid(undefined);
      setBegun(mark);
      const { language, theme } = now.current;
      line.current = bridge(
        own,
        { language, theme, kept: text },
        {
          ask: async (command, body, signal) => {
            const word = await plugins.word(library, plugin, now.current.language, command, body, signal); // prettier-ignore
            if ("data" in word) return word.data;
            throw new Trouble(word.trouble.text, word.trouble.field);
          },
          add: async (circuit, signal) => {
            setSaid(undefined);
            try {
              const made = await plugins.draw(circuit, signal);
              const to = await give(made);
              if (to === null) throw new Problem("plugin_alone");
              setSaid([
                texts.addedTo[0].replace("%", () => made.name).replace("#", () => to), // prettier-ignore
                texts.addedTo[1].replace("%", () => made.name).replace("#", () => to), // prettier-ignore
              ]);
            } catch (e) {
              // Another page has come, and nobody waits for this one.
              if (!signal.aborted) setSaid(now.current.explained(e).text);
              throw e;
            }
          },
          save: (name, data) => program().save(name, data),
          keep,
          wrong: () => setSaid(texts.wrong),
          fault: (e) => now.current.explained(e),
        },
      );
    };
    const hear = (e: MessageEvent) => void hello(e);
    addEventListener("message", hear);
    return () => {
      gone = true;
      clearTimeout(late);
      removeEventListener("message", hear);
      line.current?.end();
      line.current = null;
    };
  }, [mark, library, plugin, give, now]);
  useEffect(() => {
    if (begun) box.current?.focus();
  }, [begun]);
  useEffect(() => line.current?.look({ language, theme }), [language, theme]);

  return (
    <main className="screen">
      {found === null && <p className="gone">{t(texts.gone)}</p>}
      {found && (
        <iframe
          key={mark}
          ref={box}
          title={name ?? ""}
          src={frame(library, plugin)}
          sandbox="allow-scripts allow-forms"
          allow="clipboard-write"
          referrerPolicy="no-referrer"
          data-waits={mark !== begun || undefined}
        />
      )}
      {said && (
        <div className="foot" role="status">
          <p>{typeof said === "string" ? said : t(said)}</p>
          <button
            type="button"
            className="tool"
            onClick={() => setSaid(undefined)}
          >
            {t(texts.hide)}
          </button>
        </div>
      )}
    </main>
  );
}

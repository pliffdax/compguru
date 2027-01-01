import { useCallback, useEffect, useId, useState } from "react";
import { base64, explain, Problem, useModal, useSpeech, type Board, type Words } from "../board"; // prettier-ignore
import {
  both,
  plugins,
  type Library,
  type List,
  type Seen,
  type Tool as Plugin,
} from "./api";
import { Tool, type Values } from "./Tool";
import { texts } from "./words";

/** What the person looked at the last time, and what was in the fields. */
export interface Desk {
  open?: string;
  values: Record<string, Values>;
}

/** Something of a library that is in the list on the left. */
type Item = { key: string; library: Library } & (
  { tool: Plugin } | { block: { id: string; name: string } } | { only: true }
);
const itemsOf = (library: Library): Item[] => {
  const all = things(library);
  // Without anything it is in the list itself, or nobody could remove it.
  const only = { key: library.id, library, only: true } as const;
  return all.length ? all : [only];
};
const things = (library: Library): Item[] => [
  ...library.plugins.map((tool) => ({
    key: `${library.id}/plugin/${tool.id}`,
    library,
    tool,
  })),
  ...library.blocks.map((block) => ({
    key: `${library.id}/block/${block.id}`,
    library,
    block,
  })),
];

/** The libraries of the program: what they calculate, and what they bring. */
export function Plugins({
  desk,
  onDesk,
  onBlock,
  onCircuit,
  onOpen,
  sure,
  news,
  onClose,
}: {
  desk: Desk;
  onDesk: (desk: Desk) => void;
  /** Without a project there is no place for a block. */
  onBlock?: (library: string, block: string) => void;
  onCircuit: (name: string, board: Board) => void;
  /** Opens the page of a plugin. */
  onOpen: (library: string, plugin: string) => Promise<void>;
  /** Asks a question with two answers. */
  sure: (question: Words, yes: Words, no: Words) => Promise<boolean>;
  /** Another number when another window may have changed something. */
  news: number;
  onClose: () => void;
}) {
  const { t } = useSpeech();
  const heading = useId();
  const dialog = useModal();
  const [list, setList] = useState<List | null>(null);
  const [offer, setOffer] = useState<{ seen: Seen; data: string } | null>(null);
  const [said, setSaid] = useState("");
  const [opening, setOpening] = useState(false);
  const fail = useCallback(
    (e: unknown) => {
      const { code, field } = e instanceof Problem ? e : new Problem("fault");
      setSaid(explain(code, field, t));
    },
    [t],
  );
  // The same list stays the same object, or a plugin would be asked anew at every
  // change in some project.
  const look = useCallback(
    () =>
      plugins.list().then((now) => {
        const same = (was: List | null) =>
          JSON.stringify(was) === JSON.stringify(now);
        setList((was) => (same(was) ? was : now));
      }, fail),
    [fail],
  );
  useEffect(() => void look(), [look, news]);

  const libraries = list?.libraries ?? [];
  const items = libraries.flatMap(itemsOf);
  const open = items.find((i) => i.key === desk.open) ?? items.at(0);
  const choose = (key: string) => {
    setSaid("");
    setOffer(null);
    onDesk({ ...desk, open: key });
  };
  const take = async (file: File) => {
    setSaid("");
    const data = await base64(file);
    setOffer({ seen: await plugins.look(data), data });
  };
  const install = async ({ seen, data }: { seen: Seen; data: string }) => {
    setSaid("");
    await plugins.add(data);
    await look();
    setOffer(null);
    const first = itemsOf(seen.library).at(0);
    if (first) onDesk({ ...desk, open: first.key });
  };
  const drop = async (library: Library) => {
    const [en, uk] = both(library.name);
    const question: Words = [
      texts.dropSure[0].replace("%", () => en),
      texts.dropSure[1].replace("%", () => uk),
    ];
    if (!(await sure(question, texts.drop, texts.cancel))) return;
    setSaid("");
    await plugins.drop(library.id);
    await look();
  };
  const file = (main: boolean) => (
    <label className={main ? "button main" : "link"}>
      {t(texts.add)}
      <input
        type="file"
        className="unseen"
        accept=".cglib,.CGLIB"
        onChange={(e) => {
          const chosen = e.target.files?.[0];
          e.target.value = "";
          if (chosen) take(chosen).catch(fail);
        }}
      />
    </label>
  );
  return (
    <dialog
      ref={dialog}
      className="plugins"
      aria-labelledby={heading}
      onClose={onClose}
    >
      <header>
        <h1 id={heading}>{t(texts.title)}</h1>
        <button
          type="button"
          className="button"
          onClick={() => dialog.current?.close()}
        >
          {t(texts.close)}
        </button>
      </header>
      {items.length > 0 && (
        <nav aria-label={t(texts.title)}>
          {libraries.map((l) => {
            const all = itemsOf(l);
            return (
              <section key={l.id}>
                {/* A library with one thing in it says its name twice. */}
                {all.length > 1 && <h2>{t(both(l.name))}</h2>}
                <ul>
                  {all.map((item) => (
                    <li key={item.key}>
                      <button
                        type="button"
                        aria-current={
                          (!offer && item.key === open?.key) || undefined
                        }
                        onClick={() => choose(item.key)}
                      >
                        {"tool" in item
                          ? t(both(item.tool.name))
                          : "block" in item
                            ? item.block.name
                            : t(both(item.library.name))}
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            );
          })}
          {file(false)}
        </nav>
      )}
      <div className="pane">
        {said && (
          <p className="warning" role="alert">
            {said}
          </p>
        )}
        {offer ? (
          <Offer
            seen={offer.seen}
            onInstall={() => void install(offer).catch(fail)}
            onCancel={() => {
              setSaid("");
              setOffer(null);
            }}
          />
        ) : !list ? null : !open ? (
          <div className="empty">
            <p>{t(texts.nothing)}</p>
            {file(true)}
          </div>
        ) : (
          <>
            {"tool" in open ? (
              <>
                <h2>{t(both(open.tool.name))}</h2>
                <p>{t(both(open.tool.about))}</p>
                {open.tool.page ? (
                  <div className="row">
                    <button
                      type="button"
                      className="button"
                      disabled={opening}
                      onClick={() => {
                        setOpening(true);
                        onOpen(open.library.id, open.tool.id)
                          .then(() => dialog.current?.close(), fail)
                          .finally(() => setOpening(false));
                      }}
                    >
                      {t(texts.opens)}
                    </button>
                  </div>
                ) : (
                  <Tool
                    key={open.key}
                    library={open.library}
                    tool={open.tool}
                    values={desk.values[open.key] ?? {}}
                    onValues={(values) => {
                      setSaid("");
                      onDesk({
                        open: open.key,
                        values: { ...desk.values, [open.key]: values },
                      });
                    }}
                    onCircuit={(name, board) => {
                      dialog.current?.close();
                      onCircuit(name, board);
                    }}
                  />
                )}
              </>
            ) : "only" in open ? (
              <>
                <h2>{t(both(open.library.name))}</h2>
                <p>{t(texts.only)}</p>
              </>
            ) : (
              <>
                <h2>{open.block.name}</h2>
                <p>{t(texts.block)}</p>
                <div className="row">
                  <button
                    type="button"
                    className="button"
                    disabled={!onBlock}
                    onClick={() => {
                      dialog.current?.close();
                      onBlock?.(open.library.id, open.block.id);
                    }}
                  >
                    {t(texts.addBlock)}
                  </button>
                  {!onBlock && (
                    <span className="hint">{t(texts.noProject)}</span>
                  )}
                </div>
              </>
            )}
            <details key={open.library.id}>
              <summary>
                {t(texts.more)}: {t(both(open.library.name))}{" "}
                {open.library.version}
              </summary>
              <About library={open.library} />
              <button
                type="button"
                className="button"
                onClick={() => void drop(open.library).catch(fail)}
              >
                {t(texts.drop)}
              </button>
            </details>
          </>
        )}
        {list && list.broken.length > 0 && !offer && (
          <p className="hint">
            {t(texts.broken)} {list.broken.join(", ")}
          </p>
        )}
      </div>
    </dialog>
  );
}

/** What a file has inside, before it is taken in. */
function Offer({
  seen: { library, now, older, same },
  onInstall,
  onCancel,
}: {
  seen: Seen;
  onInstall: () => void;
  onCancel: () => void;
}) {
  const { t } = useSpeech();
  return (
    <>
      <h2>
        {t(both(library.name))}{" "}
        <small>
          {now && now !== library.version && `${now} → `}
          {library.version}
        </small>
      </h2>
      {older && <p className="warning">{t(texts.older)}</p>}
      <About library={library} full />
      {library.plugins.length > 0 && <p className="hint">{t(texts.safe)}</p>}
      <div className="row">
        {same ? (
          <span className="hint">{t(texts.same)}</span>
        ) : (
          <button type="button" className="button main" onClick={onInstall}>
            {t(now ? texts.update : texts.install)}
          </button>
        )}
        <button type="button" className="button" onClick={onCancel}>
          {t(texts.cancel)}
        </button>
      </div>
    </>
  );
}

function About({ library: l, full }: { library: Library; full?: boolean }) {
  const { t } = useSpeech();
  const rows: [Words, string][] = [
    [texts.author, l.author || t(texts.unknown)],
    [texts.licence, l.licence || t(texts.unknown)],
  ];
  if (full) {
    const names = l.plugins.map((p) => t(both(p.name))).join(", ");
    if (names) rows.push([texts.plugins, names]);
    const blocks = l.blocks.map((b) => b.name).join(", ");
    if (blocks) rows.push([texts.blocks, blocks]);
  }
  const inside = l.inside.map((name) => t(both(name))).join(", ");
  if (inside) rows.push([texts.inside, inside]);
  return (
    <>
      <dl>
        {rows.map(([name, value]) => (
          <div key={name[0]}>
            <dt>{t(name)}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {l.about.en && <p className="told">{t(both(l.about)).trim()}</p>}
    </>
  );
}

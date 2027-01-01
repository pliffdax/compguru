import {
  Fragment,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { api, base64, explain, fileName, Icon, Item, Problem, program, Speaks, useNow, useSpeech, type Board, type Own, type Panel, type Views, type Words } from "../board"; // prettier-ignore
import { byFolder } from "../lib/folders";
import { circuitOf, core, type Label, type Overview, type Taken } from "./core";
import { GiveDialog, NameDialog, UpdateDialog, type Offer } from "./Dialog";
import { Plugins, Screen, type Desk, type Look } from "../plugins";
import { Looks } from "./Looks";
import { Half, Shown as Circuit, type Tabs, type Ways } from "./Half";
import { keep, kept } from "./kept";
import type { Shell } from "./shell";
import { Start } from "./Start";
import { Version } from "./Version";
import { texts } from "./words";

export type Settings = Look;
/** What this window shows. It stays when the window is loaded anew. */
interface Shown {
  project: number | null;
  halves: Tabs[];
  /** The half that the keys are for. */
  at: number;
  rail: boolean;
  /** From which circuit each one was looked into. */
  from?: Record<string, string>;
  /** A window with only the diagram or the table of its one circuit. */
  panel?: { is: Panel; time: number };
}
type Again = (sure: boolean) => Promise<Taken>;
const nothing: Tabs = { tabs: [], open: null };

function beginning(): Shown {
  const asked = new URLSearchParams(location.search);
  const [project, circuit] = [asked.get("project"), asked.get("circuit")];
  const blank = { project: null, halves: [nothing], at: 0, rail: true };
  if (!project) return kept("window", blank);
  // The address is only for the beginning.
  history.replaceState(null, "", location.pathname);
  const is = asked.get("panel");
  const time = Number(asked.get("time"));
  const kind = (["diagram", "table"] as const).find((k) => k === is);
  const panel = kind && { is: kind, time };
  const half = circuit ? { tabs: [circuit], open: circuit } : nothing;
  return { ...blank, project: Number(project), halves: [half], rail: !circuit, panel }; // prettier-ignore
}

/** A window for the page of a plugin, and not for a project. */
const asked = new URLSearchParams(location.search);
const plugin = asked.get("plugin");

/** Such a window has no storage, and the one that has opened it says how it looks. */
function settled(): Settings {
  const language = navigator.language.startsWith("uk") ? "uk" : "en";
  if (!plugin) return kept("settings", { language, theme: "system" });
  const theme = asked.get("theme");
  return {
    language: asked.get("language") === "uk" ? "uk" : "en",
    theme: theme === "light" || theme === "dark" ? theme : "system",
  };
}

export function App({ shell }: { shell: Shell }) {
  const [settings, setSettings] = useState(settled);
  useEffect(() => {
    if (!plugin) {
      keep("settings", settings);
      shell.look(settings);
    }
    const root = document.documentElement;
    root.lang = settings.language;
    root.style.colorScheme = settings.theme === "system" ? "" : settings.theme;
  }, [shell, settings]);
  useEffect(() => {
    if (!plugin) return;
    return shell.looking(({ language, theme }) => {
      setSettings({ language, theme });
      // Loaded anew, the window reads it here.
      asked.set("language", language);
      asked.set("theme", theme);
      history.replaceState(null, "", `?${asked}`);
    });
  }, [shell]);
  return (
    <Speaks language={settings.language}>
      {plugin ? (
        <PluginWindow shell={shell} address={plugin} settings={settings} />
      ) : (
        <Window shell={shell} settings={settings} onSettings={setSettings} />
      )}
    </Speaks>
  );
}

const dark = matchMedia("(prefers-color-scheme: dark)");
const watch = (act: () => void) => {
  dark.addEventListener("change", act);
  return () => dark.removeEventListener("change", act);
};

function PluginWindow({
  shell,
  address,
  settings: { language, theme },
}: {
  shell: Shell;
  address: string;
  settings: Settings;
}) {
  const night = useSyncExternalStore(watch, () => dark.matches);
  const [news, setNews] = useState(0);
  useEffect(() => shell.listen(() => setNews((n) => n + 1)), [shell]);
  const show = useCallback(
    (title: string) => void shell.show(null, title, language),
    [shell, language],
  );
  return (
    <Screen
      address={address}
      frame={shell.frame}
      theme={theme === "system" ? (night ? "dark" : "light") : theme}
      news={news}
      show={show}
      give={shell.give}
    />
  );
}

function Window({
  shell,
  settings,
  onSettings,
}: {
  shell: Shell;
  settings: Settings;
  onSettings: (next: Settings) => void;
}) {
  const { t } = useSpeech();
  const [shown, setShown] = useState(beginning);
  const [views, setViews] = useState<Views>(() =>
    kept("views", { diagram: true, table: false }),
  );
  const [overview, setOverview] = useState<Overview | null>(null);
  const [said, setSaid] = useState<Words | string | undefined>(() => {
    const code = new URLSearchParams(location.search).get("refused");
    return code ? explain(code, "", t) : undefined;
  });
  const [naming, setNaming] = useState(false);
  const [giving, setGiving] = useState(false);
  /** `again` takes the same library once more, now that the person agrees. */
  const [offer, setOffer] = useState<{ is: Offer; again: Again }>();
  const [plugins, setPlugins] = useState(false);
  /** Counts what the core has told all windows. */
  const [news, setNews] = useState(0);
  const [desk, setDesk] = useState<Desk>(() => kept("plugins", { values: {} }));
  const [brought, setBrought] = useState<Own[]>();
  /** Where the elements stand, for the half that is worked in. */
  const [side, setSide] = useState<HTMLElement | null>(null);
  const [asked, setAsked] = useState<{ id: string; byKeys: boolean }>();
  const { project } = shown;
  useEffect(() => keep("window", shown), [shown]);
  useEffect(() => keep("views", views), [views]);
  useEffect(() => keep("plugins", desk), [desk]);
  const fail = useCallback(
    (e: unknown) => {
      const { code, field } = e instanceof Problem ? e : new Problem("fault");
      if (code !== "stopped") setSaid(explain(code, field, t));
    },
    [t],
  );

  // The project --------------------------------------------------------------
  const look = useCallback(() => {
    if (project === null) return;
    core.project(project).then(setOverview, (e: unknown) => {
      // It is closed, here or in another window.
      if (e instanceof Problem && e.code === "project_missing")
        setShown((s) => ({
          ...s,
          project: null,
          halves: [nothing],
          at: 0,
          from: undefined,
        }));
      else fail(e);
    });
  }, [project, fail]);
  useEffect(() => {
    look();
    return shell.listen(() => {
      look();
      setNews((n) => n + 1);
    });
  }, [shell, look]);
  const now = overview?.id === project ? overview : null;
  // Its first circuit opens by itself, and a deleted one goes.
  const [checked, setChecked] = useState<Overview | null>(null);
  if (now && checked !== now) {
    setChecked(now);
    const known = { has: (id: string) => circuitOf(now, id) !== undefined };
    const halves = shown.halves.map(({ tabs, open }) => {
      const left = tabs.filter((id) => known.has(id));
      return { tabs: left, open: open && known.has(open) ? open : (left.at(-1) ?? null) }; // prettier-ignore
    });
    const first = checked?.id !== now.id && halves.every((h) => !h.tabs.length);
    if (first) halves[0] = { tabs: [now.main], open: now.main };
    if (JSON.stringify(halves) !== JSON.stringify(shown.halves))
      setShown({ ...shown, ...trimmed(halves, shown.at) });
  }
  const first = shown.halves[0].open;
  const alone = now && first ? circuitOf(now, first) : undefined;
  const title = !now
    ? "Comp Guru"
    : shown.panel
      ? `${alone?.name}: ${t(texts[shown.panel.is]).toLowerCase()}`
      : `${now.unsaved ? "• " : ""}${now.name}`;
  useEffect(() => {
    void shell.show(project, title, settings.language);
  }, [shell, project, title, settings.language]);

  const enter = (id: number | null) => {
    if (id !== null)
      setShown((s) => ({
        ...s,
        project: id,
        halves: [nothing],
        at: 0,
        from: undefined,
      }));
  };
  const create = () =>
    core.create(t(texts.untitled), `${t(texts.circuit)} 1`).then(enter, fail);
  const open = (path?: string) => shell.open(path).then(enter, fail);
  const save = async (as: boolean) => {
    if (!now) return;
    try {
      if (await shell.store(now.id, now.name, as)) setSaid(texts.saved);
    } catch (e) {
      if (!(e instanceof Problem && e.code === "project_changed")) {
        fail(e);
        return;
      }
      const sure = await shell.ask(t(texts.overwriteSure), t(texts.overwrite), t(texts.cancel)); // prettier-ignore
      if (sure) await shell.store(now.id, now.name, as, true).catch(fail);
    }
  };
  /** To all projects. This one stays open, and unsaved work waits there. */
  const home = () => {
    setSaid(undefined);
    // Its first circuit opens again when the person comes back.
    setChecked(null);
    setShown((s) => ({ ...s, project: null, halves: [nothing], at: 0, from: undefined })); // prettier-ignore
  };
  const leave = async () => {
    if (!now) return;
    const sure = !now.unsaved || (await shell.ask(t(texts.closeSure), t(texts.closeYes), t(texts.cancel))); // prettier-ignore
    if (sure) await core.close(now.id, true).then(look, fail);
  };

  // Circuits -----------------------------------------------------------------
  /** A name that no circuit has yet. The first automaton has no number. */
  const free = (kind: Words, n = 1): string => {
    const name = n > 1 || kind === texts.circuit ? `${t(kind)} ${n}` : t(kind);
    const taken = now?.circuits.some((c) => c.name === name);
    return taken ? free(kind, n + 1) : name;
  };
  /** The tab waits for the list, which names it. */
  const opened = (come: Promise<string>, words?: Words) => {
    if (!now) return;
    come
      .then(async (id) => {
        const o = await core.project(now.id);
        setOverview(o);
        setChecked(o);
        ways.open(id);
        if (words) setSaid(words);
      })
      .catch(fail);
  };
  const ways: Ways = {
    // A circuit is open in one place, and asking for it again goes there.
    open: (id, half, from) => {
      // What was said belongs to what the person did before.
      setSaid(undefined);
      setShown((s) => {
        const ways = Object.entries(s.from ?? {}).filter(([to]) => to !== id);
        const there = s.halves.findIndex((h) => h.tabs.includes(id));
        const at = there >= 0 ? there : (half ?? s.at);
        const halves = s.halves.map(
          (h, i) =>
          i !== at
            ? h
            : { tabs: h.tabs.includes(id) ? h.tabs : [...h.tabs, id], open: id }, // prettier-ignore
        );
        return { ...s, halves, at, from: Object.fromEntries(from ? [...ways, [id, from]] : ways) }; // prettier-ignore
      });
    },
    close: (id) =>
      setShown((s) => ({ ...s, ...trimmed(s.halves.map(without(id)), s.at) })),
    beside: (id) =>
      setShown((s) => {
        const from = s.halves.findIndex((h) => h.tabs.includes(id));
        const rest = s.halves.map(without(id));
        const to = from === 0 ? 1 : 0;
        const other = rest[to] ?? nothing;
        const halves = [...rest];
        halves[to] = { tabs: [...other.tabs, id], open: id };
        return { ...s, halves, at: to };
      }),
    window: (id) => {
      if (!now) return;
      shell.window(now.id, id).then(() => ways.close(id), fail);
    },
    apart: (id, is, time) => {
      if (now) shell.window(now.id, id, { is, time }).catch(fail);
    },
    add: (board, name, words, sets) => {
      if (!now) return;
      const { id } = now;
      const called = name ?? free(texts.circuit, now.circuits.length + 1);
      const come = core.add(id, called, board).then(async (circuit) => {
        if (sets) await core.putSets(id, circuit, sets);
        return circuit;
      });
      opened(come, words);
    },
    machine: (graph, name, like) => {
      // It is drawn first, and tried after that.
      setViews((v) => ({ ...v, tries: false }));
      if (now) opened(core.addGraph(now.id, name ?? free(texts.machine), graph, like)); // prettier-ignore
    },
    come: (circuit, words) => {
      setViews((v) => ({ ...v, tries: false }));
      opened(circuit, words);
    },
    remove: (id) => {
      const name = now?.circuits.find((c) => c.id === id)?.name;
      if (!now || !name) return;
      const question = t(texts.removeSure).replace("%", () => name);
      shell
        .ask(question, t(texts.delete), t(texts.cancel))
        .then((sure) => (sure ? core.remove(now.id, id).then(look) : undefined))
        .catch(fail);
    },
    brought: () => setBrought(undefined),
    taken: () => setAsked(undefined),
    dropLibrary: ({ id, name }) => {
      if (!now) return;
      const question = t(texts.dropSure).replace("%", () => name);
      shell
        .ask(question, t(texts.dropYes), t(texts.cancel))
        .then((sure) => (sure ? core.dropLibrary(now.id, id) : undefined))
        .catch(fail);
    },
    fail,
  };

  // Libraries ----------------------------------------------------------------
  const tell = (words: Words, name: string) =>
    setSaid([words[0].replace("%", () => name), words[1].replace("%", () => name)]); // prettier-ignore
  const taken = (again: Again, what: Taken) => {
    if (what.done === "offer") setOffer({ is: what, again });
    else if (what.done === "updated") {
      const [en, uk] = texts.libraryUpdated;
      const [back, last] = what.used ? texts.libraryBack : ["", ""];
      tell([`${en} ${back}`, `${uk} ${last}`], what.name);
    } else
      tell(what.done === "added" ? texts.libraryAdded : texts.librarySame, what.name); // prettier-ignore
  };
  const takeLibrary = async (file: File) => {
    if (!now) return;
    if (/\.afl$/i.test(file.name)) {
      const found = await api.read(file);
      const open = shown.halves[shown.at].open;
      if (!("library" in found)) setSaid(texts.notLibrary);
      else if (!now.circuits.some((c) => c.id === open && !c.machine))
        setSaid(texts.noCircuit);
      else setBrought(found.library);
      return;
    }
    const data = await base64(file);
    const take: Again = (sure) => core.takeLibrary(now.id, data, sure);
    taken(take, await take(false));
  };
  const takeBlock = async (library: string, block: string) => {
    if (!now) return;
    const take: Again = (sure) => core.takeBlock(now.id, library, block, sure);
    taken(take, await take(false));
  };
  /** The project that was begun for a circuit. The next one may come before the window
   * shows it. */
  const begun = useRef<number | null>(null);
  useEffect(() => {
    begun.current = null;
  }, [project]);
  /** What a plugin has made. Without a project it begins one. Gives its name. */
  const made = async (name: string, board: Board) => {
    const into = project ?? begun.current;
    if (into !== null) {
      const circuit = await core.add(into, name, board);
      const o = await core.project(into);
      setOverview(o);
      setChecked(o);
      ways.open(circuit);
      setSaid(texts.circuitAdded);
      return o.name;
    }
    const id = await core.create(t(texts.untitled), name);
    begun.current = id;
    const { main, name: called } = await core.project(id);
    await core.change(id, main, 0, board, false);
    enter(id);
    return called;
  };
  const taking = useNow(made);
  // The windows of plugins that were opened from this one.
  useEffect(
    () => shell.taking(({ name, board }) => taking.current(name, board)),
    [shell, taking],
  );
  /** Says what is wrong with the label, and leaves other faults to all. */
  const give = async (label: Label) => {
    if (!now) return null;
    try {
      const data = await core.giveLibrary(now.id, label);
      const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      const name = fileName(`${now.name} ${label.version.trim()}`, "cg");
      if (await program().save(name, new Blob([bytes]))) setSaid(texts.given);
    } catch (e) {
      if (e instanceof Problem && e.code.startsWith("version"))
        return explain(e.code, e.field, t);
      fail(e);
    }
    return null;
  };

  // The menu of the system and the keys of a browser --------------------------
  const act = useNow((command: string) => {
    const acts: Record<string, () => unknown> = {
      new: create,
      open: () => open(),
      save: () => save(false),
      "save-as": () => save(true),
      close: leave,
      // The last window of a project with unsaved work asks first.
      "close-window": async () => {
        const sure = await shell.ask(t(texts.closeSure), t(texts.closeYes), t(texts.cancel)); // prettier-ignore
        if (!sure || !now) return;
        await core.close(now.id, true);
        await shell.leave();
      },
      circuit: () => ways.add(),
    };
    void acts[command]?.();
  });
  useEffect(() => shell.menu((command) => act.current(command)), [shell, act]);
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const command = { s: e.shiftKey ? "save-as" : "save", o: "open" }[e.key.toLowerCase()]; // prettier-ignore
      if (!command) return;
      e.preventDefault();
      act.current(command);
    };
    document.addEventListener("keydown", keys);
    return () => document.removeEventListener("keydown", keys);
  }, [act]);

  const seen = useMemo(
    () => new Set(shown.halves.flatMap((h) => h.open ?? [])),
    [shown.halves],
  );
  const pluginDesk = plugins && (
    <Plugins
      desk={desk}
      onDesk={setDesk}
      onBlock={now ? (l, b) => void takeBlock(l, b).catch(fail) : undefined}
      onCircuit={(name, board) => void made(name, board).catch(fail)}
      onOpen={(library, plugin) => shell.plugin(library, plugin, settings)}
      sure={(question, yes, no) => shell.ask(t(question), t(yes), t(no))}
      news={news}
      onClose={() => setPlugins(false)}
    />
  );
  if (project === null)
    return (
      <>
        <Start
          shell={shell}
          settings={settings}
          onSettings={onSettings}
          said={said}
          onNew={create}
          onOpen={open}
          onEnter={enter}
          onExample={(key) =>
            void core.example(key, settings.language).then(enter, fail)
          }
          onPlugins={() => setPlugins(true)}
        />
        {pluginDesk}
      </>
    );
  if (!now) return null;
  const only = shown.panel && shown.halves[0].open;
  if (only)
    return (
      <main className="program panel">
        <Circuit
          {...{ overview: now, circuit: only, said, views, ways }}
          panel={shown.panel}
          active
          side={null}
          bar={null}
          onViews={setViews}
        />
      </main>
    );
  return (
    <main className="program" data-rail={shown.rail || undefined}>
      <aside className="rail" aria-label={t(texts.more)} hidden={!shown.rail}>
        <header>
          <button
            type="button"
            className="project"
            title={[t(texts.home), now.path].filter(Boolean).join("\n")}
            aria-label={`${t(texts.home)}: ${now.name}`}
            onClick={home}
          >
            <Icon is="back" />
            <span>{now.name}</span>
          </button>
          <button
            type="button"
            className="icon save"
            data-unsaved={now.unsaved || undefined}
            disabled={!now.unsaved && now.path !== null}
            aria-label={t(texts.save)}
            title={t(now.unsaved ? texts.saveNow : texts.save)}
            onClick={() => void save(false)}
          >
            <Icon is="save" />
          </button>
          <button
            type="button"
            className="icon"
            popoverTarget="project-menu"
            aria-label={t(texts.more)}
            title={t(texts.more)}
          >
            <Icon is="more" />
          </button>
          <div id="project-menu" popover="auto" className="menu project-menu">
            <ul>
              <Item onClick={create}>{t(texts.newProject)}</Item>
              <Item onClick={() => void open()}>{t(texts.open)}</Item>
              <Item onClick={() => void save(true)}>{t(texts.saveAs)}</Item>
              <Item onClick={() => setNaming(true)}>
                {t(texts.renameProject)}
              </Item>
              <Item onClick={() => void leave()}>{t(texts.close)}</Item>
            </ul>
            <ul>
              <li>
                <label>
                  {t(texts.addLibrary)}
                  <small>{t(texts.addLibraryFor)}</small>
                  <input
                    type="file"
                    className="unseen"
                    accept=".cg,.afl,.CG,.AFL"
                    onChange={(e) => {
                      const file = e.target.files?.[0];
                      e.target.value = "";
                      e.target.closest<HTMLElement>("[popover]")?.hidePopover();
                      if (file) takeLibrary(file).catch(fail);
                    }}
                  />
                </label>
              </li>
              <Item
                hint={t(texts.giveLibraryFor)}
                onClick={() => setGiving(true)}
              >
                {t(texts.giveLibrary)}
              </Item>
              <Item hint={t(texts.pluginsFor)} onClick={() => setPlugins(true)}>
                {t(texts.plugins)}
              </Item>
            </ul>
            <Looks settings={settings} onSettings={onSettings} />
            <Version shell={shell} />
          </div>
        </header>
        <section className="circuits">
          <h2>
            {t(texts.circuits)}
            <button
              type="button"
              className="icon"
              aria-label={t(texts.addMachine)}
              title={t(texts.addMachine)}
              onClick={() => ways.machine()}
            >
              <Icon is="flow" />
            </button>
            <button
              type="button"
              className="icon"
              aria-label={t(texts.add)}
              title={t(texts.add)}
              onClick={() => ways.add()}
            >
              <Icon is="plus" />
            </button>
          </h2>
          <div className="list">
            {byFolder(now.circuits).map(({ folder, all }) => (
              <Fragment key={folder}>
                {folder && <h3>{folder}</h3>}
                <ul>
                  {all.map((c) => {
                    const here = shown.halves[shown.at]?.open;
                    const own = now.circuits.find((o) => o.id === here);
                    const inside = own?.around.includes(c.id);
                    return (
                      <li key={c.id}>
                        <button
                          type="button"
                          aria-current={
                            c.id === here ? "page" : seen.has(c.id) || undefined
                          }
                          title={c.note || undefined}
                          onClick={() => ways.open(c.id)}
                        >
                          {c.name}
                        </button>
                        {now.circuits.length > 1 && (
                          <button
                            type="button"
                            className="drop"
                            aria-label={`${t(texts.drop)}: ${c.name}`}
                            title={t(texts.drop)}
                            onClick={() => ways.remove(c.id)}
                          >
                            <Icon is="bin" />
                          </button>
                        )}
                        {own && c.id !== here && (
                          <button
                            type="button"
                            className="put"
                            disabled={inside || own.machine}
                            aria-label={`${t(texts.put)}: ${c.name}`}
                            title={t(
                              own.machine
                                ? texts.intoGraph
                                : inside
                                  ? texts.around
                                  : texts.put,
                            )}
                            data-draggable
                            onPointerDown={(e) => {
                              if (e.button === 0 && e.pointerType === "mouse")
                                setAsked({ id: c.id, byKeys: false });
                            }}
                            onClick={(e) => {
                              if (e.detail === 0)
                                setAsked({ id: c.id, byKeys: true });
                            }}
                          >
                            <Icon is="chip" />
                          </button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </Fragment>
            ))}
          </div>
        </section>
        <div ref={setSide} className="elements" />
      </aside>
      <button
        type="button"
        className="fold"
        aria-expanded={shown.rail}
        aria-label={t(texts.list)}
        title={t(texts.list)}
        onClick={() => setShown((s) => ({ ...s, rail: !s.rail }))}
      >
        <Icon is="side" />
      </button>
      <div className="halves">
        {shown.halves.map((tabs, i) => (
          <Half
            key={i}
            overview={now}
            tabs={tabs}
            from={shown.from}
            active={i === shown.at}
            said={said}
            asked={asked}
            brought={brought}
            plus={!shown.rail}
            side={side}
            views={views}
            onViews={setViews}
            onFocus={() => {
              if (i !== shown.at) setShown((s) => ({ ...s, at: i }));
            }}
            onShut={
              shown.halves.length > 1
                ? () =>
                    setShown((s) => ({
                      ...s,
                      halves: s.halves.filter((_, k) => k !== i),
                      at: 0,
                    }))
                : undefined
            }
            ways={ways}
          />
        ))}
      </div>
      {naming && (
        <NameDialog
          name={now.name}
          onName={(name) => core.renameProject(now.id, name).catch(fail)}
          onClose={() => setNaming(false)}
        />
      )}
      {giving && (
        <GiveDialog
          given={now.given}
          onGive={give}
          onClose={() => setGiving(false)}
        />
      )}
      {offer && (
        <UpdateDialog
          offer={offer.is}
          onUpdate={() => {
            offer.again(true).then((what) => taken(offer.again, what), fail);
          }}
          onClose={() => setOffer(undefined)}
        />
      )}
      {pluginDesk}
    </main>
  );
}

const without =
  (id: string) =>
  (h: Tabs): Tabs => {
    const i = h.tabs.indexOf(id);
    if (i < 0) return h;
    const tabs = h.tabs.filter((t) => t !== id);
    return { tabs, open: h.open === id ? (tabs[Math.min(i, tabs.length - 1)] ?? null) : h.open }; // prettier-ignore
  };

/** A half without tabs goes, unless it is the last one. */
function trimmed(halves: Tabs[], at: number) {
  const left = halves.filter((h) => h.tabs.length);
  return {
    halves: left.length ? left : [nothing],
    at: Math.min(at, Math.max(0, left.length - 1)),
  };
}

import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../lib/Icon";
import { byFolder } from "../lib/folders";
import { useSpeech } from "../lib/language";
import type { Tool } from "./Desk";
import { known, whole } from "./families";
import { find } from "./find";
import { usual } from "./Placing";
import { linked, type Board, type Brought, type Shelf } from "./sheet";
import { texts } from "./words";

/** The library whose elements are in sight. It stays so in the next circuit. */
let unfolded: string | null = null;

const nameOf = ({ name, title, key }: Brought) => name || title || key;

/** The elements as a person draws them, by their kinds. */
export function Library({
  board,
  libraries,
  afdk,
  tool,
  onCircuit,
  onAfdk,
  onDrop: onLeave,
  onTool,
}: {
  board: Board;
  libraries: Shelf[];
  tool: Tool | null;
  /** Takes an element of a library into the hand. */
  onCircuit: (key: string, byKeys: boolean) => void;
  /** Elements out of AFDK's libraries that some circuit has, and how one of
      them comes to this one. */
  afdk: Brought[];
  onAfdk: (key: string, byKeys: boolean) => void;
  /** The project does not need a library any more. */
  onDrop: (library: Shelf) => void;
  /** `byKeys` when it is taken with the keyboard. */
  onTool: (tool: Tool | null, byKeys?: boolean) => void;
}) {
  const { t } = useSpeech();
  const [wanted, setWanted] = useState("");
  // One at a time, or the ordinary elements would be far below. The one that
  // has just come opens by itself.
  const [open, setOpen] = useState(unfolded);
  const [seen, setSeen] = useState(libraries);
  if (seen !== libraries) {
    setSeen(libraries);
    const come = libraries.find((l) => seen.every((s) => s.id !== l.id));
    if (come) setOpen(come.id);
  }
  useEffect(() => {
    unfolded = open;
  }, [open]);
  const { signal, groups, own } = useMemo(() => find(wanted), [wanted]);
  const mine = board.library
    .filter((o) => !linked(o.key))
    .map(({ key, name, note, folder, shape: { title } }) => ({
      ...{ key, name, title, note, folder },
    }));
  const has = new Set(mine.map((o) => o.key));
  const brought = [...mine, ...afdk.filter((o) => !has.has(o.key))].filter(
    (o) => own([nameOf(o), ...(o.folder ?? [])].join(" ")),
  );
  // The name of a library brings all of it.
  const shelves = libraries.flatMap((l) => {
    const elements = l.elements.filter((e) =>
      own([l.name, ...e.folder, e.name].join(" ")),
    );
    return elements.length ? [{ ...l, elements }] : [];
  });
  const key = tool?.as === "part" ? tool.key : null;
  const current = key ? known(key)?.family : undefined;
  const pick = (next: string, byKeys = false) =>
    onTool({ as: "part", key: next }, byKeys);
  const pickAfdk = (key: string, byKeys: boolean) =>
    has.has(key) ? pick(key, byKeys) : onAfdk(key, byKeys);
  const drop = () => onTool(null);
  return (
    <div className="library" role="group" aria-label={t(texts.elements)}>
      <label className="find">
        <Icon is="search" />
        {/* It keeps its text by itself: a page drawn anew in the very moment
            of typing would put the old one back. */}
        <input
          type="search"
          defaultValue=""
          placeholder={t(texts.search)}
          aria-label={t(texts.search)}
          onChange={(e) => setWanted(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.currentTarget.value = "";
              setWanted("");
            }
            if (e.key !== "Enter" || !wanted.trim()) return;
            const first = groups.at(0)?.families.at(0);
            if (signal) onTool({ as: "name" }, true);
            else if (first) pick(usual(first), true);
            else if (shelves.length)
              onCircuit(shelves[0].elements[0].key, true); // prettier-ignore
            else if (brought.length) pickAfdk(brought[0].key, true);
          }}
        />
      </label>
      <div className="library-list">
        {signal && (
          <button
            type="button"
            className="naming"
            aria-pressed={tool?.as === "name"}
            onClick={(e) =>
              tool?.as === "name"
                ? drop()
                : onTool({ as: "name" }, e.detail === 0)
            }
          >
            <span aria-hidden>x</span>
            {t(texts.signalName)}
          </button>
        )}
        {shelves.map((l) => (
          <Shelved
            key={l.id}
            library={l}
            open={open === l.id || Boolean(wanted.trim())}
            onOpen={() => setOpen(open === l.id ? null : l.id)}
            current={key}
            onPick={onCircuit}
            onDrop={() => onLeave(l)}
          />
        ))}
        {groups.map((g) => (
          <section key={g.id}>
            <h2>{t(g.name)}</h2>
            <div className="tiles">
              {g.families.map((f) => (
                <Tile
                  key={f.id}
                  sign={f.sign}
                  not={f.not}
                  legs={f.legs}
                  name={t(f.name)}
                  current={current === f}
                  onPick={(byKeys) => pick(usual(f), byKeys)}
                  onDrop={drop}
                />
              ))}
            </div>
          </section>
        ))}
        {!signal && !groups.length && !brought.length && !shelves.length && (
          <p className="hint">{t(texts.noElement)}</p>
        )}
        {brought.length > 0 && (
          <section>
            <h2>{t(texts.brought)}</h2>
            {byFolder(brought).map(({ folder, all }) => (
              <Fragment key={folder}>
                {folder && <h3>{folder}</h3>}
                <div className="tiles">
                  {all.map((o) => (
                    <Tile
                      key={o.key}
                      sign={o.title.slice(0, 3)}
                      name={nameOf(o)}
                      note={o.note}
                      current={key === o.key}
                      onPick={(byKeys) => pickAfdk(o.key, byKeys)}
                      onDrop={drop}
                    />
                  ))}
                </div>
              </Fragment>
            ))}
          </section>
        )}
      </div>
    </div>
  );
}

/** The elements of one library. Their names are longer than those of parts. */
function Shelved({
  library: { name, version, author, licence, elements },
  open,
  onOpen,
  current,
  onPick,
  onDrop,
}: {
  library: Shelf;
  open: boolean;
  onOpen: () => void;
  current: string | null;
  onPick: (key: string, byKeys: boolean) => void;
  onDrop: () => void;
}) {
  const { t } = useSpeech();
  const by = [author, licence].filter(Boolean).join(", ");
  return (
    <section className="shelf">
      <details open={open}>
        <summary
          title={[name, by].filter(Boolean).join("\n")}
          onClick={(e) => {
            e.preventDefault();
            onOpen();
          }}
        >
          <h2>{name}</h2>
          {version}
        </summary>
        {byFolder(elements).map(({ folder, all }) => (
          <Fragment key={folder}>
            {folder && <h3>{folder}</h3>}
            <ul>
              {all.map((e) => (
                <li key={e.key}>
                  <button
                    type="button"
                    title={[e.name, e.note].filter(Boolean).join("\n")}
                    aria-pressed={current === e.key}
                    data-draggable
                    onPointerDown={(p) => {
                      if (p.button === 0 && p.pointerType === "mouse")
                        onPick(e.key, false);
                    }}
                    onClick={(p) => {
                      // The keyboard clicks without a number.
                      if (p.detail === 0) onPick(e.key, true);
                    }}
                  >
                    {e.name}
                  </button>
                </li>
              ))}
            </ul>
          </Fragment>
        ))}
      </details>
      <button
        type="button"
        className="drop"
        aria-label={`${t(texts.dropLibrary)}: ${name}`}
        title={t(texts.dropLibrary)}
        onClick={onDrop}
      >
        <Icon is="bin" />
      </button>
    </section>
  );
}

function Tile({
  sign,
  not,
  legs = [2, 1],
  name,
  note,
  current,
  onPick,
  onDrop,
}: {
  sign: string;
  not?: boolean;
  /** How many legs the picture has on each side. */
  legs?: readonly [left: number, right: number];
  name: string;
  /** What its author says of it. */
  note?: string;
  current: boolean;
  onPick: (byKeys: boolean) => void;
  /** The same element again: the hand is free. */
  onDrop: () => void;
}) {
  const held = useRef(false);
  const rows = (n: number) =>
    Array.from({ length: n }, (_, i) => (22 * (i + 1)) / (n + 1) + 1);
  // Three letters as large as two would touch the frame.
  const small = sign.length > 2;
  return (
    <button
      type="button"
      className="tile"
      aria-label={whole(name)}
      title={note || undefined}
      aria-pressed={current}
      data-draggable
      // A press takes the element, so that it can be dragged to the sheet.
      onPointerDown={(e) => {
        held.current = current;
        if (e.button === 0 && e.pointerType === "mouse" && !current)
          onPick(false);
      }}
      // The keyboard clicks without a number.
      onClick={(e) => {
        if (e.detail === 0) onPick(true);
        else if (!held.current) onPick(false);
        // Two quick clicks are one that was meant well.
        else if (e.detail === 1) onDrop();
      }}
    >
      <svg width="46" height="24" viewBox="0 0 46 24" aria-hidden>
        {rows(legs[0]).map((y) => (
          <path key={y} d={`M4 ${y}H11`} />
        ))}
        {rows(legs[1]).map((y) => (
          <path key={y} d={`M${not ? 39.5 : 35} ${y}H42`} />
        ))}
        <rect x="11" y="1" width="24" height="22" />
        {not &&
          rows(legs[1]).map((y) => <circle key={y} cx="37.4" cy={y} r="2.3" />)}
        <text
          x="23"
          y={small ? 15.2 : 16}
          style={small ? { fontSize: 9 } : undefined}
        >
          {sign}
        </text>
      </svg>
      {name}
    </button>
  );
}

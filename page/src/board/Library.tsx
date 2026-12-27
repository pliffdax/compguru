import { useMemo, useState } from "react";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import type { Tool } from "./Desk";
import { known, titleOf, whole } from "./families";
import { find } from "./find";
import { OwnDialog } from "./OwnDialog";
import { usual } from "./Placing";
import type { Board, Circuit, Own } from "./sheet";
import { texts } from "./words";

/** The elements as a person draws them, by their kinds. */
export function Library({
  board,
  others,
  tool,
  onTool,
  onOwn,
  onFail,
}: {
  board: Board;
  /** The other circuits. */
  others: Circuit[];
  tool: Tool | null;
  /** `byKeys` when it is taken with the keyboard. */
  onTool: (tool: Tool, byKeys?: boolean) => void;
  /** Says the keys that they have in this drawing. */
  onOwn: (own: Own[]) => string[];
  onFail: (cause: unknown) => void;
}) {
  const { t } = useSpeech();
  const [wanted, setWanted] = useState("");
  const [making, setMaking] = useState(false);
  const { signal, groups, own } = useMemo(() => find(wanted), [wanted]);
  const mine = board.library.filter((o) =>
    own(titleOf(o.key, board.library, t)),
  );
  const key = tool?.as === "part" ? tool.key : null;
  const current = key ? known(key)?.family : undefined;
  const pick = (next: string, byKeys = false) =>
    onTool({ as: "part", key: next }, byKeys);
  return (
    <div className="library" role="group" aria-label={t(texts.elements)}>
      <label className="find">
        <Icon is="search" />
        <input
          type="search"
          value={wanted}
          placeholder={t(texts.search)}
          aria-label={t(texts.search)}
          onChange={(e) => setWanted(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") setWanted("");
            if (e.key !== "Enter" || !wanted.trim()) return;
            const first = groups.at(0)?.families.at(0);
            if (signal) onTool({ as: "name" }, true);
            else if (first) pick(usual(first), true);
            else if (mine.length) pick(mine[0].key, true);
          }}
        />
      </label>
      <div className="library-list">
        {signal && (
          <button
            type="button"
            className="naming"
            aria-pressed={tool?.as === "name"}
            onClick={(e) => onTool({ as: "name" }, e.detail === 0)}
          >
            <span aria-hidden>x</span>
            {t(texts.signalName)}
          </button>
        )}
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
                />
              ))}
            </div>
          </section>
        ))}
        {!signal && !groups.length && !mine.length && (
          <p className="hint">{t(texts.noElement)}</p>
        )}
        <section>
          <h2>{t(texts.own)}</h2>
          {mine.length > 0 && (
            <div className="tiles">
              {mine.map((o) => (
                <Tile
                  key={o.key}
                  sign={o.shape.title.slice(0, 3)}
                  name={titleOf(o.key, board.library, t)}
                  current={key === o.key}
                  onPick={(byKeys) => pick(o.key, byKeys)}
                />
              ))}
            </div>
          )}
          {!board.library.length && <p className="hint">{t(texts.noOwn)}</p>}
          <button
            type="button"
            className="link"
            onClick={() => setMaking(true)}
          >
            {t(texts.ownFrom)}
          </button>
        </section>
      </div>
      {making && (
        <OwnDialog
          others={others}
          onClose={() => setMaking(false)}
          onMade={(own, byKeys) => {
            setMaking(false);
            const [key] = onOwn([own]);
            const take = () => pick(key, byKeys);
            // The sheet can have the focus only when the window is gone.
            if (byKeys) requestAnimationFrame(take);
            else take();
          }}
          onFail={onFail}
        />
      )}
    </div>
  );
}

function Tile({
  sign,
  not,
  legs = [2, 1],
  name,
  current,
  onPick,
}: {
  sign: string;
  not?: boolean;
  /** How many legs the picture has on each side. */
  legs?: readonly [left: number, right: number];
  name: string;
  current: boolean;
  onPick: (byKeys: boolean) => void;
}) {
  const rows = (n: number) =>
    Array.from({ length: n }, (_, i) => (22 * (i + 1)) / (n + 1) + 1);
  // Three letters as large as two would touch the frame.
  const small = sign.length > 2;
  return (
    <button
      type="button"
      className="tile"
      aria-label={whole(name)}
      aria-pressed={current}
      data-draggable
      // A press takes the element, so that it can be dragged to the sheet.
      onPointerDown={(e) => {
        if (e.button === 0 && e.pointerType === "mouse") onPick(false);
      }}
      // The keyboard clicks without a number.
      onClick={(e) => onPick(e.detail === 0)}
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

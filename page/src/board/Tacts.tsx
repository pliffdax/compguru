import { useEffect, useRef } from "react";
import { copyTable } from "../lib/copy";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { Scroll } from "../lib/Scroll";
import { Symbol } from "../lib/Symbol";
import { CopyTool } from "../lib/Tools";
import { ui } from "../lib/words";
import { before, type Signal } from "./run";
import { Splitter } from "./Splitter";
import { texts } from "./words";

/** A generator that can be the clock, and what to call it. */
export interface Clock {
  element: number;
  name: string;
}

/**
 * A circuit with a memory, tact by tact: a row for each of them, with what was
 * on the inputs and what the rest came to. The last row waits for the next
 * tact, and its inputs are set by a click.
 */
export function Tacts({
  signals,
  ends,
  clocks,
  clock,
  onClock,
  onPress,
  onTact,
  onSignals,
  onClose,
  wide,
  onWide,
}: {
  /** Without the clock itself, which is the same in every row. */
  signals: Signal[];
  /** The moment before the first tact, and the end of each. */
  ends: number[];
  clocks: Clock[];
  clock: number;
  onClock: (element: number) => void;
  onPress: (signal: string) => void;
  onTact: () => void;
  onSignals: () => void;
  onClose: () => void;
  wide?: number;
  onWide: (wide: number | undefined) => void;
}) {
  const { t } = useSpeech();
  const aside = useRef<HTMLElement>(null);
  const table = useRef<HTMLTableElement>(null);
  const inputs = signals.filter((s) => s.input);
  const rest = signals.filter((s) => !s.input);
  useEffect(() => {
    table.current?.tBodies[0].rows
      .item(ends.length)
      ?.scrollIntoView({ block: "nearest" });
  }, [ends.length]);
  const cells = (all: Signal[], at: number | null) =>
    all.map((s, i) => (
      <td key={s.name} className={i ? undefined : "first"}>
        {at === null ? "" : before(s, at)}
      </td>
    ));
  return (
    <aside
      ref={aside}
      className="board-truth tacts"
      aria-label={t(texts.tacts)}
      style={wide ? { inlineSize: wide, maxInlineSize: "70cqi" } : undefined}
    >
      <Splitter
        of={aside}
        side="left"
        name={t(texts.pullTable)}
        least={240}
        spare={320}
        onSize={onWide}
      />
      <header>
        <h2>{t(texts.tacts)}</h2>
        {clocks.length > 1 && (
          <select
            aria-label={t(texts.clock)}
            title={t(texts.clock)}
            value={clock}
            onChange={(e) => onClock(Number(e.target.value))}
          >
            {clocks.map((c) => (
              <option key={c.element} value={c.element}>
                {c.name}
              </option>
            ))}
          </select>
        )}
        <button
          type="button"
          className="icon"
          aria-label={`${t(texts.tacts)}: ${t(ui.close).toLowerCase()}`}
          title={t(ui.close)}
          onClick={onClose}
        >
          <Icon is="close" />
        </button>
      </header>
      {signals.length > 0 ? (
        <Scroll label={t(texts.tacts)} className="truth-rows">
          <table ref={table} aria-label={t(texts.tacts)}>
            <thead>
              <tr>
                <th scope="col">№</th>
                {[...inputs, ...rest].map((s, i) => (
                  <th
                    key={s.name}
                    scope="col"
                    className={
                      i === 0 || i === inputs.length ? "first" : undefined
                    }
                  >
                    <Symbol name={s.name} />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {ends.map((at, k) => (
                <tr key={k}>
                  <th scope="row">{k}</th>
                  {cells(inputs, k ? at : null)}
                  {cells(rest, at)}
                </tr>
              ))}
              <tr className="next">
                <th scope="row">{Math.max(1, ends.length)}</th>
                {inputs.map((s, i) => (
                  <td key={s.name} className={i ? undefined : "first"}>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={s.value === "1"}
                      aria-label={s.name}
                      onClick={() => onPress(s.name)}
                    >
                      {s.value}
                    </button>
                  </td>
                ))}
                {cells(rest, null)}
              </tr>
            </tbody>
          </table>
        </Scroll>
      ) : (
        <p className="hint">{t(texts.noSignals)}</p>
      )}
      <footer>
        <button type="button" className="button main" onClick={onTact}>
          {t(texts.nextTact)}
        </button>
        <p className="hint">{t(texts.tactHint)}</p>
        {signals.length > 0 && (
          <div className="truth-tools">
            <button type="button" className="tool" onClick={onSignals}>
              {t(texts.signals)}
            </button>
            <CopyTool
              name={ui.copyTable}
              take={async () => {
                if (table.current) await copyTable(table.current);
              }}
            />
          </div>
        )}
      </footer>
    </aside>
  );
}

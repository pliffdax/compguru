import {
  memo,
  useCallback,
  useEffect,
  useId,
  useRef,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { Icon } from "../lib/Icon";
import { Scroll } from "../lib/Scroll";
import { useSpeech } from "../lib/language";
import { ui } from "../lib/words";
import { copyTable } from "../lib/copy";
import { Symbol } from "../lib/Symbol";
import { CopyTool } from "../lib/Tools";
import { tooLarge, type TruthTable } from "./run";
import { Splitter } from "./Splitter";
import { texts, troubleOf } from "./words";

/**
 * The truth table beside the circuit. It points at the row that is on the
 * inputs now, and a row that is clicked goes to the inputs.
 */
export function Truth({
  table,
  now,
  drawn: outside,
  onRow,
  onSignals,
  onApart,
  onClose,
  wide,
  onWide,
}: {
  table: TruthTable | null;
  /** The values of the inputs in the order of the table. */
  now: string;
  /** Those of the outputs on the drawing, once it is quiet. */
  drawn: string | null;
  onRow: (row: string) => void;
  onSignals: () => void;
  /** Neither of them in a window of its own. */
  onApart?: () => void;
  onClose?: () => void;
  /** The width that the person has pulled it to. */
  wide?: number;
  onWide?: (wide: number | undefined) => void;
}) {
  const { t } = useSpeech();
  const title = useId();
  const aside = useRef<HTMLElement>(null);
  const drawn = useRef<HTMLTableElement>(null);
  const { inputs = [], outputs = [], rows = [], problems = [] } = table ?? {};
  const large = problems.find((p) => p.code === tooLarge);
  // A window of its own has a clock of its own, so no row is the one of now.
  const current =
    inputs.length && onClose ? rows.findIndex((r) => r.startsWith(now)) : -1;
  useEffect(() => {
    drawn.current?.tBodies[0].rows
      .item(current)
      ?.scrollIntoView({ block: "nearest" });
  }, [current]);
  // With a function that stays the same only the two rows that change are drawn.
  const act = useRef(onRow);
  useEffect(() => {
    act.current = onRow;
  });
  const go = useCallback((row: string) => act.current(row), []);
  const marks = rows.join("");
  const keeps =
    current >= 0 &&
    outside !== null &&
    rows[current].slice(inputs.length) !== outside;
  const full = rows.length > 0 && inputs.length + outputs.length > 0;
  let body: ReactNode;
  if (!full)
    body = (
      <p className="hint">
        {t(large ? troubleOf(large) : table ? texts.noSignals : texts.counting)}
      </p>
    );
  else
    body = (
      <Scroll label={t(texts.truth)} className="truth-rows">
        <table ref={drawn} role="grid" aria-label={t(texts.truth)}>
          <thead>
            <tr>
              {[...inputs, ...outputs].map((name, i) => (
                <th
                  key={i}
                  scope="col"
                  className={i === inputs.length ? "first" : undefined}
                >
                  <Symbol name={name} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, i) => (
              <Row
                key={i}
                row={row}
                inputs={inputs.length}
                current={i === current}
                stop={i === Math.max(0, current)}
                onRow={go}
              />
            ))}
          </tbody>
        </table>
      </Scroll>
    );
  return (
    <aside
      ref={aside}
      className="board-truth"
      aria-labelledby={title}
      style={wide ? { inlineSize: wide, maxInlineSize: "70cqi" } : undefined}
    >
      {onWide && (
        <Splitter
          of={aside}
          side="left"
          name={t(texts.pullTable)}
          least={240}
          spare={320}
          onSize={onWide}
        />
      )}
      <header>
        <h2 id={title}>{t(texts.truth)}</h2>
        {onApart && (
          <button
            type="button"
            className="icon"
            aria-label={`${t(texts.truth)}: ${t(texts.apart).toLowerCase()}`}
            title={t(texts.apart)}
            onClick={onApart}
          >
            <Icon is="apart" />
          </button>
        )}
        {onClose && (
          <button
            type="button"
            className="icon"
            aria-label={`${t(texts.truth)}: ${t(ui.close).toLowerCase()}`}
            title={t(ui.close)}
            onClick={onClose}
          >
            <Icon is="close" />
          </button>
        )}
      </header>
      {body}
      <footer>
        {current >= 0 && <p className="hint">{t(texts.tableHint)}</p>}
        {keeps && <p className="hint">{t(texts.keeping)}</p>}
        {marks.includes("?") && <p className="hint">{t(texts.restless)}</p>}
        {marks.includes("z") && <p className="hint">{t(texts.free)}</p>}
        <div className="truth-tools">
          {inputs.length + outputs.length > 0 && (
            <button type="button" className="tool" onClick={onSignals}>
              {t(texts.signals)}
            </button>
          )}
          {full && (
            <CopyTool
              name={ui.copyTable}
              take={async () => {
                if (drawn.current) await copyTable(drawn.current);
              }}
            />
          )}
        </div>
      </footer>
    </aside>
  );
}

const along: Partial<
  Record<string, (row: HTMLTableRowElement) => Element | null | undefined>
> = {
  ArrowDown: (row) => row.nextElementSibling,
  ArrowUp: (row) => row.previousElementSibling,
  Home: (row) => row.parentElement?.firstElementChild,
  End: (row) => row.parentElement?.lastElementChild,
};

const Row = memo(function Row({
  row,
  inputs,
  current,
  stop,
  onRow,
}: {
  row: string;
  inputs: number;
  /** It is on the inputs now. */
  current: boolean;
  /** The Tab key comes to one row, the arrows go on from it. */
  stop: boolean;
  onRow: (row: string) => void;
}) {
  const keys = (e: KeyboardEvent<HTMLTableRowElement>) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") onRow(row);
    else {
      const next = along[e.key]?.(e.currentTarget);
      if (!(next instanceof HTMLTableRowElement)) return;
      next.focus();
      next.click();
    }
    // The arrows would move what is chosen on the sheet as well.
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <tr
      aria-selected={current}
      tabIndex={stop ? 0 : -1}
      onClick={() => onRow(row)}
      onKeyDown={keys}
    >
      {[...row].map((value, i) => (
        <td key={i} className={i === inputs ? "first" : undefined}>
          {value}
        </td>
      ))}
    </tr>
  );
});

import { useEffect, type RefObject } from "react";
import { before, type Signal, type Walk as Walked } from "../board/run";
import { useSpeech } from "../lib/language";
import { Symbol } from "../lib/Symbol";
import { stepOf, type Lit, type Machine } from "./graph";
import { texts } from "./words";

/** What an automaton has done, tact by tact. The last row waits for the next
 * one, and its inputs are set by a click. */
export function Walk({
  table,
  machine,
  walk,
  signals,
  state,
  time,
  lit,
  onLit,
  onPress,
}: {
  table: RefObject<HTMLTableElement | null>;
  machine: Machine;
  walk?: Walked;
  signals: Signal[];
  state: number;
  time: number;
  lit?: string;
  onLit: (lit: Lit | undefined) => void;
  onPress: (signal: string) => void;
}) {
  const { t } = useSpeech();
  const known = new Map(signals.map((s) => [s.name, s]));
  const of = (names: string[]) => names.flatMap((n) => known.get(n) ?? []);
  const [inputs, outputs] = [of(machine.inputs), of(machine.outputs)];
  const tacts = (walk?.tacts ?? []).filter(([at]) => at <= time);
  const first = (walk?.before ?? 0) + 1;
  const count = tacts.length;
  useEffect(() => {
    table.current?.tBodies[0]?.rows.item(count)?.scrollIntoView({ block: "nearest" }); // prettier-ignore
  }, [table, count, first]);
  /** What the automaton has seen: an input that changes together with C has
   * its new value already. */
  const seen = (s: Signal, at: number) =>
    (s.changes.findLast(([t]) => t <= at) ?? s.changes[0])?.[1] ?? "";
  const rows = tacts.map(([at, from, to], k) => {
    const on = inputs.map((s) => seen(s, at));
    // The outputs keep their values until the next clock, or until R.
    const reset = known.get("R")?.changes.find(([t, v]) => t > at && v === "0");
    const next = Math.min(reset?.[0] ?? Infinity, tacts.at(k + 1)?.[0] ?? time + 1); // prettier-ignore
    const way = stepOf(machine, from, to, (i) => on[i])?.way;
    return { key: `tact ${at} ${from} ${to} ${on.join("")}`, from, on, next, way }; // prettier-ignore
  });
  // Time has gone back, and the tact that was looked at is another one now.
  const lost = lit?.startsWith("tact ") && !rows.some((r) => r.key === lit);
  useEffect(() => {
    if (lost) onLit(undefined);
  }, [lost, onLit]);
  const edge = (i: number) => (i ? undefined : "first");
  return (
    <table ref={table} aria-label={t(texts.tacts)} className="walk">
      <thead>
        <tr>
          <th scope="col">№</th>
          <th scope="col">{t(texts.state)}</th>
          {[inputs, outputs].map((all) =>
            all.map((s, i) => (
              <th key={s.name} scope="col" className={edge(i)}>
                <Symbol name={s.name} />
              </th>
            )),
          )}
        </tr>
      </thead>
      <tbody>
        {rows.map(({ key: row, from, on, next, way }, k) => {
          const turn = () => onLit(lit === row || !way ? undefined : { row, way }); // prettier-ignore
          return (
            <tr
              key={row}
              aria-selected={lit === row}
              tabIndex={0}
              onClick={turn}
              onKeyDown={(e) => {
                if (e.key !== "Enter") return;
                e.preventDefault();
                e.stopPropagation();
                turn();
              }}
            >
              <th scope="row">{first + k}</th>
              <td>
                <Symbol name={`S${from}`} />
              </td>
              {on.map((value, i) => (
                <td
                  key={inputs[i].name}
                  className={edge(i)}
                  data-on={value === "1" || undefined}
                >
                  {value}
                </td>
              ))}
              {outputs.map((s, i) => {
                const value = before(s, next);
                return (
                  <td
                    key={s.name}
                    className={edge(i)}
                    data-on={value === "1" || undefined}
                  >
                    {value}
                  </td>
                );
              })}
            </tr>
          );
        })}
        <tr className="next" aria-current="true">
          <th scope="row">{first + count}</th>
          <td>
            <Symbol name={`S${state}`} />
          </td>
          {inputs.map((s, i) => (
            <td key={s.name} className={edge(i)}>
              <button
                type="button"
                role="switch"
                aria-checked={s.value === "1"}
                aria-label={s.name}
                onClick={(e) => {
                  onPress(s.name);
                  if (e.detail) e.currentTarget.blur();
                }}
              >
                {s.value}
              </button>
            </td>
          ))}
          {outputs.map((s, i) => (
            <td key={s.name} className={edge(i)} />
          ))}
        </tr>
      </tbody>
    </table>
  );
}

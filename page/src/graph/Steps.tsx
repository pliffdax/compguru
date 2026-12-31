import { useRef, useState, type KeyboardEvent, type RefObject } from "react";
import type { Signal, Walk as Walked } from "../board/run";
import { Splitter } from "../board/Splitter";
import { copyTable } from "../lib/copy";
import { useSpeech } from "../lib/language";
import { useAnswer } from "../lib/useAnswer";
import { Symbol } from "../lib/Symbol";
import { CopyTool } from "../lib/Tools";
import { Choice } from "./Choice";
import { copyFunctions, Formulas } from "./Formulas";
import type { Functions, Graph, Lit, Machine, Paths, Step } from "./graph";
import { Inverse } from "./Inverse";
import { PathList, pathsText } from "./PathList";
import { Walk } from "./Walk";
import { faultOf, texts } from "./words";

/**
 * What the automaton does: what it has done tact by tact, from each state where it goes, the formulas of its
 * flip-flops and outputs, or the ways through the whole graph.
 */
export function Steps({
  graph,
  machine,
  state,
  walk,
  signals,
  time,
  lit,
  onLit,
  onPress,
  onTrigger,
  onFunctions,
  onPaths,
  onFail,
  onShow,
  wide,
  onWide,
}: {
  graph: Graph;
  machine: Machine;
  /** Where it is now. */
  state: number;
  walk?: Walked;
  /** All signals at the moment that is shown. */
  signals: Signal[];
  time: number;
  /** The row whose way the graph shows. */
  lit?: string;
  onLit: (lit: Lit | undefined) => void;
  onPress: (signal: string) => void;
  /** Other flip-flops for the formulas. Nothing for a graph that stays as it is. */
  onTrigger?: (trigger: Graph["trigger"]) => void;
  onFunctions: (graph: Graph) => Promise<Functions>;
  onPaths: (graph: Graph) => Promise<Paths>;
  onFail: (cause: unknown) => void;
  onShow: (block: string) => void;
  /** The width that the person has pulled it to. */
  wide?: number;
  onWide?: (wide: number | undefined) => void;
}) {
  const { t } = useSpeech();
  const aside = useRef<HTMLElement>(null);
  const table = useRef<HTMLTableElement>(null);
  const [side, setSide] = useState<"tacts" | "steps" | "functions" | "paths">(
    "tacts",
  );
  const [form, setForm] = useState<"least" | "full">("least");
  const { faults, steps } = machine;
  const works = steps.length > 0;
  const formulas = side === "functions" && works;
  const functions = useAnswer(formulas ? graph : null, onFunctions, onFail);
  const through = side === "paths" && works;
  const paths = useAnswer(through ? graph : null, onPaths, onFail);
  const nameOf = (id: string) =>
    graph.blocks.find((b) => b.id === id)?.text ?? "";
  return (
    <aside
      ref={aside}
      className="board-truth graph-steps"
      aria-label={t(texts[side])}
      style={wide ? { inlineSize: wide, maxInlineSize: "70cqi" } : undefined}
    >
      {onWide && (
        <Splitter
          of={aside}
          side="left"
          name={t(texts.pull)}
          least={300}
          spare={320}
          onSize={onWide}
        />
      )}
      <header>
        <Choice
          name={t(texts.shown)}
          all={[
            ["tacts", t(texts.tacts)],
            ["steps", t(texts.steps)],
            ["functions", t(texts.functions)],
            ["paths", t(texts.paths)],
          ]}
          now={side}
          onChoose={(next) => {
            setSide(next);
            onLit(undefined);
          }}
        />
      </header>
      <div className="graph-steps-body">
        {faults.length > 0 && (
          <ul className="faults">
            {faults.map(({ block, ...fault }, i) => (
              <li key={i}>
                {block ? (
                  <button
                    type="button"
                    className="link"
                    onClick={() => onShow(block)}
                  >
                    {t(faultOf(fault, nameOf(block)))}
                  </button>
                ) : (
                  t(faultOf(fault, ""))
                )}
              </li>
            ))}
          </ul>
        )}
        {works && side === "tacts" && (
          <>
            <Walk
              {...{
                table,
                machine,
                walk,
                signals,
                state,
                time,
                lit,
                onLit,
                onPress,
              }}
            />
            <p className="hint">{t(texts.tactsHint)}</p>
          </>
        )}
        {works && side === "steps" && (
          <Table
            table={table}
            machine={machine}
            trigger={graph.trigger}
            state={state}
            lit={lit}
            onLit={onLit}
          />
        )}
        {formulas && onTrigger && (
          <div className="graph-triggers">
            <span>{t(texts.triggers)}</span>
            <Choice
              name={t(texts.triggers)}
              all={[
                ["d", "D"],
                ["t", "T"],
                ["jk", "JK"],
                ["rs", "RS"],
              ]}
              now={graph.trigger ?? "d"}
              onChoose={(is) => onTrigger(is === "d" ? undefined : is)}
            />
          </div>
        )}
        {formulas && functions && (
          <Formulas
            functions={functions}
            form={form}
            onForm={setForm}
            clocked={graph.type === "mealy"}
          />
        )}
        {through && paths && <PathList {...{ graph, paths, lit, onLit }} />}
      </div>
      {works && (
        <footer>
          <div className="truth-tools">
            <CopyTool
              key={side}
              name={copies[side]}
              disabled={(formulas && !functions) || (through && !paths)}
              take={async () => {
                if (formulas) await copyFunctions(functions, form);
                else if (through && paths)
                  await navigator.clipboard.writeText(pathsText(graph, paths));
                else if (table.current) await copyTable(table.current);
              }}
            />
          </div>
        </footer>
      )}
    </aside>
  );
}

const copies = {
  tacts: texts.copyTacts,
  steps: texts.copySteps,
  functions: texts.copyFunctions,
  paths: texts.copyPaths,
};

const along: Partial<
  Record<string, (row: HTMLTableRowElement) => Element | null | undefined>
> = {
  ArrowDown: (row) => row.nextElementSibling,
  ArrowUp: (row) => row.previousElementSibling,
  Home: (row) => row.parentElement?.firstElementChild,
  End: (row) => row.parentElement?.lastElementChild,
};

/** A row that is clicked shows its way on the graph, and hides it again. */
function Table({
  table,
  machine: { inputs, codes, steps },
  trigger = "d",
  state,
  lit,
  onLit,
}: {
  table: RefObject<HTMLTableElement | null>;
  machine: Machine;
  trigger?: Graph["trigger"];
  state?: number;
  lit?: string;
  onLit: (lit: Lit | undefined) => void;
}) {
  const { t } = useSpeech();
  const way = steps.findIndex((_, i) => lit === `step ${i}`);
  const turn = (i: number) =>
    onLit(way === i ? undefined : { row: `step ${i}`, way: steps[i].way });
  const keys = (e: KeyboardEvent<HTMLTableRowElement>, i: number) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const next = along[e.key]?.(e.currentTarget);
    if (e.key === "Enter" || e.key === " ") turn(i);
    else if (next instanceof HTMLTableRowElement) next.focus();
    else return;
    // The space would be a tact.
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <table ref={table} role="grid" aria-label={t(texts.steps)}>
      <thead>
        <tr>
          {[texts.state, texts.when, texts.next, texts.out].map((w) => (
            <th key={w[0]} scope="col">
              {t(w)}
            </th>
          ))}
          <th scope="col" title={t(texts.sets)} aria-label={t(texts.sets)}>
            {trigger.toUpperCase()}
          </th>
        </tr>
      </thead>
      <tbody>
        {steps.map((step, i) => (
          <tr
            key={i}
            data-first={steps.at(i - 1)?.from !== step.from || undefined}
            aria-current={state === step.from || undefined}
            aria-selected={way === i}
            tabIndex={i === Math.max(0, way) ? 0 : -1}
            onClick={() => turn(i)}
            onKeyDown={(e) => keys(e, i)}
          >
            <td>
              <State number={step.from} code={codes[step.from]} />
            </td>
            <td>
              <When step={step} inputs={inputs} />
            </td>
            <td>
              <State number={step.to} code={codes[step.to]} />
            </td>
            <td>
              <Names names={step.out} />
            </td>
            <td>
              <Names names={step.set} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const State = ({ number, code }: { number: number; code?: string }) => (
  <span className="state">
    <Symbol name={`S${number}`} /> <small>{code}</small>
  </span>
);

const When = ({ step, inputs }: { step: Step; inputs: string[] }) =>
  [...step.when].map((value, i) =>
    value === "-" ? null : (
      <span key={i} className="factor">
        {value === "0" ? (
          <Inverse name={inputs[i]} />
        ) : (
          <Symbol name={inputs[i]} />
        )}
      </span>
    ),
  );

const Names = ({ names }: { names: string[] }) =>
  names.map((name, i) => (
    <span key={name}>
      {i > 0 && ", "}
      <Symbol name={name} />
    </span>
  ));

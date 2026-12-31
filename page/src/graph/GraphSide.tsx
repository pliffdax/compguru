import { useSpeech } from "../lib/language";
import { Symbol } from "../lib/Symbol";
import { Choice } from "./Choice";
import { added, hasText, type Graph, type Kind, type Picked } from "./graph";
import { texts } from "./words";

const kinds: Kind[] = ["operation", "condition", "end"];
const shapes: Partial<Record<Kind, string>> = {
  operation: "M5 6H35V20H5ZM20 1V6M20 20V25",
  condition: "M20 4L36 13L20 22L4 13ZM20 0V4M1 13H4M36 13H39",
  end: "M12 6H28A7 7 0 0 1 28 20H12A7 7 0 0 1 12 6ZM20 1V6",
};

/** What a flowchart is made of, and which automaton comes out of it. */
export function GraphSide({
  graph,
  picked,
  onPick,
  onBring,
  onWrite,
  onChange,
}: {
  graph: Graph;
  picked: Picked | null;
  onPick: (picked: Picked) => void;
  /** A press on a block takes it, so that it can be dragged to the sheet. */
  onBring: (is: Kind) => void;
  /** A new block asks for its text at once. */
  onWrite: (block: string) => void;
  onChange: (graph: Graph) => void;
}) {
  const { t } = useSpeech();
  return (
    <div className="library">
      <div className="library-list">
        <h2>{t(texts.blocks)}</h2>
        <div className="tiles">
          {kinds.map((is) => (
            <button
              key={is}
              type="button"
              className="tile"
              data-draggable
              onPointerDown={(e) => {
                if (e.button === 0) onBring(is);
              }}
              onClick={() => {
                const next = added(graph, is, picked);
                onChange(next.graph);
                onPick({ block: next.id });
                if (hasText({ is })) onWrite(next.id);
              }}
            >
              <svg width={40} height={26} aria-hidden>
                <path d={shapes[is]} />
              </svg>
              {t(texts[is])}
            </button>
          ))}
        </div>
        <p className="hint">{t(texts.hint)}</p>
        <h2>{t(texts.type)}</h2>
        <Choice
          name={t(texts.type)}
          all={[
            ["mealy", t(texts.mealy)],
            ["moore", t(texts.moore)],
          ]}
          now={graph.type}
          onChoose={(type) => onChange({ ...graph, type })}
        />
      </div>
    </div>
  );
}

/** The inputs of an automaton that is tried. A click changes one of them. */
export function GraphInputs({
  inputs,
  reset,
  onPress,
}: {
  inputs: { name: string; value: string }[];
  /** The one that leads to the first state. */
  reset: string;
  onPress: (name: string) => void;
}) {
  const { t } = useSpeech();
  return (
    <div className="graph-inputs">
      <h2>{t(texts.inputs)}</h2>
      <ul>
        {inputs.map(({ name, value }) => (
          <li key={name}>
            <button
              type="button"
              role="switch"
              aria-checked={value === "1"}
              aria-label={name}
              onClick={(e) => {
                onPress(name);
                // The space bar is a tact again after a click.
                if (e.detail) e.currentTarget.blur();
              }}
            >
              <Symbol name={name} />
              <b>{value}</b>
            </button>
            {name === reset && <small>{t(texts.resets)}</small>}
          </li>
        ))}
      </ul>
    </div>
  );
}

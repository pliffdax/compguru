import { useEffect, useRef, useState } from "react";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { changed, removed, type Graph, type Picked } from "./graph";
import { texts } from "./words";

/** The strip of the block or of the line that is picked. */
export function GraphBar({
  graph,
  picked,
  onChange,
  onDone,
}: {
  graph: Graph;
  picked: Picked | null;
  onChange: (graph: Graph) => void;
  /** Back to the sheet, with the block still picked or not. */
  onDone: (gone: boolean) => void;
}) {
  const { t } = useSpeech();
  const block = graph.blocks.find((b) => b.id === picked?.block);
  if (!picked || !block) return null;
  const { exit } = picked;
  if (exit && !block[exit]) return null;
  const written = !exit && (block.is === "operation" || block.is === "condition"); // prettier-ignore
  const title = exit
    ? block.is === "condition"
      ? `${t(texts.line)} ${t(exit === "next" ? texts.atOne : texts.atZero)}`
      : t(texts.line)
    : t(texts[block.is]);
  return (
    <div className="placing" role="group" aria-label={title}>
      <div className="bar-line">
        <strong>{title}</strong>
        {written && (
          <Written
            key={block.id}
            name={t(block.is === "condition" ? texts.input : texts.signals)}
            example={block.is === "condition" ? "x1" : "y1, y2"}
            value={block.text ?? ""}
            onChange={(text) => onChange(changed(graph, block.id, { text }))}
            onDone={() => onDone(false)}
          />
        )}
        {(exit || block.is !== "begin") && (
          <button
            type="button"
            className="icon"
            aria-label={t(texts.remove)}
            title={t(texts.remove)}
            onClick={() => {
              onChange(removed(graph, picked));
              onDone(true);
            }}
          >
            <Icon is="bin" />
          </button>
        )}
      </div>
    </div>
  );
}

/** The text of a block. It counts when the person has finished it. */
function Written({
  name,
  example,
  value,
  onChange,
  onDone,
}: {
  name: string;
  example: string;
  value: string;
  onChange: (text: string) => void;
  onDone: () => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  /** The focus leaves the field once more after a key has decided on the text. */
  const decided = useRef(false);
  const store = (text: string | null) => {
    if (text !== null && text.trim() !== value) onChange(text.trim());
    setTyped(null);
  };
  // A block without a text asks for one at once.
  useEffect(() => {
    if (!field.current?.value) field.current?.focus({ preventScroll: true });
  }, []);
  return (
    <label className="bar-part written">
      {name}
      <input
        ref={field}
        value={typed ?? value}
        placeholder={example}
        maxLength={1000}
        spellCheck={false}
        autoCapitalize="off"
        autoComplete="off"
        onChange={(e) => setTyped(e.target.value)}
        onBlur={() => {
          if (!decided.current) store(typed);
          decided.current = false;
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") setTyped(null);
          else if (e.key === "Enter") store(typed);
          else return;
          decided.current = true;
          e.preventDefault();
          e.stopPropagation();
          onDone();
        }}
      />
    </label>
  );
}

import { useEffect, useRef } from "react";
import { useSpeech, type Board } from "../board";
import { copyTable } from "../lib/copy";
import { Scroll } from "../lib/Scroll";
import { CopyTool } from "../lib/Tools";
import { ui } from "../lib/words";
import type { Part } from "./api";
import { texts } from "./words";

/** What a plugin has said. It gives words and numbers, and all the rest is ours. */
export function Answer({
  parts,
  onCircuit,
}: {
  parts: Part[];
  onCircuit: (name: string, board: Board) => void;
}) {
  const { t } = useSpeech();
  return parts.map((part, i) => {
    switch (part.as) {
      case "text":
        return <p key={i}>{part.text}</p>;
      case "lines":
        return (
          <ul key={i} className="lines">
            {part.lines.map((line, k) => (
              <li key={k}>{line}</li>
            ))}
          </ul>
        );
      case "table":
        return <Table key={i} {...part} />;
      case "circuit":
        return (
          <div key={i} className="made">
            <p>
              <strong>{part.name}</strong>, {t(texts.elements)}{" "}
              {part.board.elements.length}
              <small>{t(texts.checked)}</small>
            </p>
            <button
              type="button"
              className="button"
              onClick={() => onCircuit(part.name, part.board)}
            >
              {t(texts.addCircuit)}
            </button>
          </div>
        );
    }
  });
}

function Table({ head, rows, mark }: Extract<Part, { as: "table" }>) {
  const table = useRef<HTMLTableElement>(null);
  // The row in question comes into sight, and the window stays where it is.
  useEffect(() => {
    const box = table.current?.closest<HTMLElement>(".rows");
    const row = table.current?.querySelector<HTMLElement>("[aria-current]");
    if (box && row)
      box.scrollTop = row.offsetTop - (box.clientHeight - row.offsetHeight) / 2;
  }, [mark, rows]);
  return (
    <div className="table">
      <Scroll label={head.join(", ")} className="rows">
        <table ref={table}>
          <thead>
            <tr>
              {head.map((name, i) => (
                <th key={i} scope="col">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, i) => (
              <tr key={i} aria-current={i === mark || undefined}>
                {row.map((cell, k) => (
                  <td key={k}>{cell}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </Scroll>
      <div className="tools">
        <CopyTool
          name={ui.copyTable}
          take={async () => {
            if (table.current) await copyTable(table.current);
          }}
        />
      </div>
    </div>
  );
}

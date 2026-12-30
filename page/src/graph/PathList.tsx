import { useSpeech } from "../lib/language";
import { Symbol } from "../lib/Symbol";
import type { Graph, Lit, Paths, Way } from "./graph";
import { Inverse } from "./Inverse";
import { texts } from "./words";

/** Every way through the graph. One that is clicked is seen on it. */
export function PathList({
  graph,
  paths: { whole, circles, more },
  lit,
  onLit,
}: {
  graph: Graph;
  paths: Paths;
  lit?: string;
  onLit: (lit: Lit | undefined) => void;
}) {
  const { t } = useSpeech();
  const blocks = new Map(graph.blocks.map((b) => [b.id, b]));
  /** From the begin straight to the end. */
  const bare = (way: Way) =>
    way.every(([id]) => blocks.get(id)?.is === "begin");
  const list = (kind: string, all: Way[]) => (
    <ul>
      {all.map((way, i) => {
        const row = `${kind} ${i}`;
        return (
          <li key={row}>
            <button
              type="button"
              aria-pressed={lit === row}
              onClick={() => onLit(lit === row ? undefined : { row, way })}
            >
              {bare(way) && "–"}
              {way.map(([id, exit], k) => {
                const { is, text = "" } = blocks.get(id) ?? {};
                if (is !== "operation" && is !== "condition") return null;
                return (
                  <span key={k}>
                    {is === "operation" ? (
                      text ? (
                        <b>{text}</b>
                      ) : (
                        "–"
                      )
                    ) : exit === "next" ? (
                      <Symbol name={text} />
                    ) : (
                      <Inverse name={text} />
                    )}{" "}
                  </span>
                );
              })}
            </button>
          </li>
        );
      })}
    </ul>
  );
  return (
    <div className="paths">
      {whole.length > 0 && (
        <section>
          <h3>{t(texts.whole)}</h3>
          {list("whole", whole)}
        </section>
      )}
      {circles.length > 0 && (
        <section>
          <h3>{t(texts.circles)}</h3>
          {list("circle", circles)}
        </section>
      )}
      {more && <p className="hint">{t(texts.morePaths)}</p>}
    </div>
  );
}

/** One line for each of them, as it is read. */
export function pathsText(graph: Graph, { whole, circles }: Paths): string {
  const blocks = new Map(graph.blocks.map((b) => [b.id, b]));
  const line = (way: Way) =>
    way
      .flatMap(([id, exit]) => {
        const { is, text = "" } = blocks.get(id) ?? {};
        if (is === "operation") return [`[${text}]`];
        if (is === "condition") return [exit === "next" ? text : `¬${text}`];
        return [];
      })
      .join(" ") || "–";
  const parts = [whole, circles].map((all) => all.map(line).join("\n"));
  return parts.filter(Boolean).join("\n\n");
}

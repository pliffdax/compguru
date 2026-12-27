import { useEffect, useState } from "react";
import { BoardPage, boardOf, empty, Speaks, useSpeech, type Board, type Views, type Words } from "./board"; // prettier-ignore

interface Circuit {
  id: string;
  name: string;
  board: Board;
}
interface Work {
  circuits: Circuit[];
  open: string;
  views: Views;
}

const texts = {
  circuits: ["Circuits", "Схеми"],
  circuit: ["Circuit", "Схема"],
  add: ["New circuit", "Нова схема"],
} as const satisfies Record<string, Words>;

/** Until the core owns the projects the browser keeps this one. */
const key = "compguru.work";
const newId = () => crypto.randomUUID().slice(0, 8);

function remembered(): Work {
  try {
    const saved = localStorage.getItem(key);
    if (saved) {
      const work = JSON.parse(saved) as Work;
      const circuits = work.circuits.map((c) => ({
        ...c,
        board: boardOf(c.board),
      }));
      return { ...work, circuits };
    }
  } catch {
    // The work begins anew.
  }
  const id = newId();
  return {
    circuits: [{ id, name: "", board: empty }],
    open: id,
    views: { diagram: true, table: false, pulses: true },
  };
}

export const App = () => (
  <Speaks language={navigator.language.startsWith("uk") ? "uk" : "en"}>
    <Work />
  </Speaks>
);

function Work() {
  const { t, language } = useSpeech();
  const [work, setWork] = useState(remembered);
  /** What a circuit says when it opens. */
  const [first, setFirst] = useState<{ id: string; words?: Words }>();
  const { circuits, open, views } = work;
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  useEffect(() => localStorage.setItem(key, JSON.stringify(work)), [work]);
  const named = circuits.map((c, i) => ({
    ...c,
    name: c.name || `${t(texts.circuit)} ${i + 1}`,
  }));
  const now = named.find((c) => c.id === open) ?? named[0];
  const add = (board: Board, words?: Words) => {
    const id = newId();
    setFirst({ id, words });
    setWork((w) => ({
      ...w,
      circuits: [...w.circuits, { id, name: "", board }],
      open: id,
    }));
  };
  const remove = (id: string) =>
    setWork((w) => {
      const left = w.circuits.filter((c) => c.id !== id);
      if (!left.length) left.push({ id: newId(), name: "", board: empty });
      return { ...w, circuits: left, open: left[0].id };
    });
  return (
    <main>
      <nav className="tabs" aria-label={t(texts.circuits)}>
        {named.map((c) => (
          <button
            key={c.id}
            type="button"
            aria-current={c === now ? "page" : undefined}
            onClick={() => setWork((w) => ({ ...w, open: c.id }))}
          >
            {c.name}
          </button>
        ))}
        <button
          type="button"
          aria-label={t(texts.add)}
          title={t(texts.add)}
          onClick={() => add(empty)}
        >
          +
        </button>
      </nav>
      <BoardPage
        key={now.id}
        name={now.name}
        board={now.board}
        others={named.filter((c) => c !== now)}
        active
        first={first?.id === now.id ? first.words : undefined}
        views={views}
        onViews={(next) => setWork((w) => ({ ...w, views: next }))}
        onChange={(board) =>
          setWork((w) => ({
            ...w,
            circuits: w.circuits.map((c) =>
              c.id === now.id ? { ...c, board } : c,
            ),
          }))
        }
        onAdd={add}
        onDelete={() => remove(now.id)}
      />
    </main>
  );
}

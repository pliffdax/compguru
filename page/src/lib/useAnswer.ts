import { useEffect, useMemo, useState } from "react";
import { useNow } from "./now";

/** The person may still be typing or moving something. */
const pause = 150;

/**
 * What the core says of the latest question. An answer to an older one is
 * dropped, and what is there stays until the next one has come.
 */
export function useAnswer<Q, A>(
  question: Q | null,
  ask: (question: Q) => Promise<A>,
  onFail: (cause: unknown) => void,
): A | null {
  const [answer, setAnswer] = useState<A | null>(null);
  // The same question may come as a new object.
  const text = useMemo(() => question && JSON.stringify(question), [question]);
  const now = useNow({ question, ask, onFail });
  useEffect(() => {
    if (text === null) return;
    let current = true;
    const timer = setTimeout(() => {
      const { question, ask, onFail } = now.current;
      if (question)
        ask(question).then(
          (is) => current && setAnswer(is),
          (e: unknown) => current && onFail(e),
        );
    }, pause);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [text, now]);
  return answer;
}

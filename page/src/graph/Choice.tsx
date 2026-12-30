/** A few short words. The chosen one has a line in ink under it. */
export const Choice = <K extends string>({
  name,
  all,
  now,
  onChoose,
}: {
  name: string;
  all: [is: K, word: string][];
  now: K;
  onChoose: (is: K) => void;
}) => (
  <div className="types" role="group" aria-label={name}>
    {all.map(([is, word]) => (
      <button
        key={is}
        type="button"
        aria-pressed={is === now}
        onClick={() => {
          if (is !== now) onChoose(is);
        }}
      >
        {word}
      </button>
    ))}
  </div>
);

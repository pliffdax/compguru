import { useEffect, useRef, useState } from "react";
import { Icon } from "./Icon";
import { useSpeech } from "./language";
import { ui, type Words } from "./words";

/** A short word about what has just been done. */
function useSaid() {
  const [said, setSaid] = useState<Words | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const say = (words: Words, time = 2500) => {
    clearTimeout(timer.current);
    setSaid(words);
    timer.current = setTimeout(() => setSaid(null), time);
  };
  return [said, say] as const;
}

/** What went well is said by the button. The rest needs a place of its own. */
const Said = ({ words }: { words: Words | null }) => {
  const { t } = useSpeech();
  return (
    <span role="status" className={words === ui.copied ? "unseen" : undefined}>
      {words && t(words)}
    </span>
  );
};

function Copy({
  name,
  done,
  disabled,
  onCopy,
}: {
  /** What it copies. */
  name: Words;
  done: boolean;
  disabled?: boolean;
  onCopy: () => void;
}) {
  const { t } = useSpeech();
  return (
    <button
      type="button"
      className="tool"
      aria-label={t(name)}
      disabled={disabled}
      onClick={onCopy}
    >
      <Icon is={done ? "done" : "copy"} />
      {/* The longer word keeps its place, so nothing jumps. */}
      <span className="either">
        <span aria-hidden={done}>{t(ui.copy)}</span>
        <span aria-hidden={!done}>{t(ui.copied)}</span>
      </span>
    </button>
  );
}

/** Copies something by itself and says how it went. */
export function CopyTool({
  name,
  disabled,
  take,
}: {
  name: Words;
  disabled?: boolean;
  /** Called by the click itself: WebKit gives the clipboard only to that. */
  take: () => Promise<void>;
}) {
  const [said, say] = useSaid();
  return (
    <>
      <Said words={said} />
      <Copy
        name={name}
        done={said === ui.copied}
        disabled={disabled}
        onCopy={() =>
          void take().then(
            () => say(ui.copied),
            () => say(ui.notCopied, 5000),
          )
        }
      />
    </>
  );
}

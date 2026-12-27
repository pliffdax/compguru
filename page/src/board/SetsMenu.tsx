import { useId } from "react";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { Item, type Sets } from "./BoardPage";
import { texts } from "./words";

/** Which of the sets of inputs is on the circuit, and how to have more. */
export function SetsMenu({
  names,
  current,
  onChoose,
  add,
  rename,
  remove,
}: Sets & { onChoose: (index: number) => void }) {
  const { t } = useSpeech();
  const menu = useId();
  const called = (i: number) => names[i] || `${t(texts.set)} ${i + 1}`;
  return (
    <>
      <button
        type="button"
        className="set"
        popoverTarget={menu}
        title={t(texts.sets)}
      >
        {called(current)}
        <Icon is="opens" />
      </button>
      <div
        id={menu}
        popover="auto"
        className="menu sets-menu"
        aria-label={t(texts.sets)}
      >
        <ul>
          {names.map((_, i) => (
            <Item key={i} current={i === current} onClick={() => onChoose(i)}>
              {called(i)}
            </Item>
          ))}
        </ul>
        <ul>
          <Item onClick={add}>{t(texts.addSet)}</Item>
          <Item onClick={rename}>{t(texts.renameSet)}</Item>
          <Item disabled={names.length < 2} onClick={remove}>
            {t(texts.removeSet)}
          </Item>
        </ul>
      </div>
    </>
  );
}

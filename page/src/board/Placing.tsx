import { useSpeech } from "../lib/language";
import { keyOf, known, titleOf, whole, type Family, type Known } from "./families"; // prettier-ignore
import { Bar } from "./Inspector";
import type { Own } from "./sheet";
import { grown, Stepper } from "./Stepper";
import { texts } from "./words";

/** A size that a person asked for once is likely the one for the next time. */
const last = new Map<string, number[]>();
export const usual = (f: Family) =>
  keyOf(f, last.get(f.id) ?? f.sizes.map((s) => s.start));
const sized = ({ family, legs }: Known, sizes: number[]) => {
  last.set(family.id, sizes);
  return keyOf(family, sizes, legs);
};
/** The same element one size larger or smaller, for the keys + and −. */
export function next(key: string, up: boolean): string {
  const found = known(key);
  const [size] = found?.family.sizes ?? [];
  if (!found || !size) return key;
  const [first, ...rest] = found.sizes;
  return sized(found, [grown(size, first, up), ...rest]);
}

/** The element in the hand of the person and how large it is. */
export function Placing({
  part,
  library,
  standard,
  onPart,
}: {
  part: string;
  library: Own[];
  /** The elements that AFDK has too. */
  standard: ReadonlySet<string> | null;
  onPart: (key: string) => void;
}) {
  const { t } = useSpeech();
  const found = library.some((o) => o.key === part) ? undefined : known(part);
  return (
    <Bar name={t(texts.placing)}>
      <strong>
        {found ? whole(t(found.family.name)) : titleOf(part, library, t)}
      </strong>
      {found?.family.sizes.map((s, i) => (
        <span key={i} className="bar-part">
          {t(s.name)}
          <Stepper
            size={s}
            name={t(s.name)}
            value={found.sizes[i]}
            onChange={(n) =>
              onPart(
                sized(
                  found,
                  found.sizes.map((v, k) => (k === i ? n : v)),
                ),
              )
            }
          />
        </span>
      ))}
      {found && standard && !standard.has(part) && (
        <small title={t(texts.notInAfdk)}>{t(texts.ourSize)}</small>
      )}
      <small>{t(texts.more)}</small>
    </Bar>
  );
}

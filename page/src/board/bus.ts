import type { Signal } from "./run";

/** As many signals as one number may join. */
const most = 64;

/**
 * The signals that are shown as one number, the highest digit first: `RG[7..0]`
 * is RG7 down to RG0, and `a, b, c` is what it says. The core reads it so too.
 */
export function wordOf(text: string): string[] | null {
  const range = /^\s*([^[\]]+)\[\s*(\d+)\s*\.\.\s*(\d+)\s*\]\s*$/.exec(text);
  if (range) {
    const [from, to] = [Number(range[2]), Number(range[3])];
    const count = Math.abs(from - to) + 1;
    if (count > most) return null;
    const by = from > to ? -1 : 1;
    return Array.from(
      { length: count },
      (_, i) => `${range[1]}${from + i * by}`,
    );
  }
  if (text.includes("[")) return null;
  const all = text.split(",").map((n) => n.trim());
  return all.length > 1 && all.length <= most && all.every(Boolean)
    ? all
    : null;
}

/** Digits as one hexadecimal number. A line that nothing drives has none. */
export function hex(digits: string): string {
  if (!/^[01]+$/.test(digits)) return /^z+$/.test(digits) ? "z" : "?";
  return BigInt(`0b${digits}`)
    .toString(16)
    .toUpperCase()
    .padStart(Math.ceil(digits.length / 4), "0");
}

/** Some signals as one, whose values are numbers. */
export function join(name: string, all: Signal[]): Signal {
  const now = all.map((s) => s.changes[0]?.[1] ?? "?");
  const next = all.map(() => 1);
  const changes: [number, string][] = [[0, hex(now.join(""))]];
  for (;;) {
    const times = all.map((s, i) => s.changes[next[i]]?.[0] ?? Infinity);
    const at = Math.min(...times);
    if (at === Infinity) break;
    times.forEach((t, i) => {
      if (t === at) now[i] = all[i].changes[next[i]++][1];
    });
    const value = hex(now.join(""));
    if (value !== changes[changes.length - 1][1]) changes.push([at, value]);
  }
  const value = hex(all.map((s) => s.value).join(""));
  return { name, input: false, value, changes, digits: all.length };
}

/** Names that differ by a number at the end, as words that could join them. */
export function likely(names: string[]): string[] {
  const rows = new Map<string, number[]>();
  for (const name of names) {
    const found = /^(.*\D)(\d+)$/.exec(name);
    if (found && String(Number(found[2])) === found[2])
      rows.set(found[1], [...(rows.get(found[1]) ?? []), Number(found[2])]);
  }
  return [...rows].flatMap(([name, all]) => {
    const [low, high] = [Math.min(...all), Math.max(...all)];
    const whole = all.length > 1 && high - low + 1 === all.length;
    return whole && all.length <= most ? [`${name}[${high}..${low}]`] : [];
  });
}

/**
 * What only looks different from window to window. `window` belongs to one of
 * them, the rest to all. Without storage everything begins anew.
 */
const place = (name: string) =>
  name === "window" ? sessionStorage : localStorage;

export function kept<T extends object>(name: string, otherwise: T): T {
  try {
    const text = place(name).getItem(`compguru.${name}`);
    return { ...otherwise, ...(JSON.parse(text ?? "{}") as Partial<T>) };
  } catch {
    return otherwise;
  }
}

export function keep(name: string, value: object) {
  try {
    place(name).setItem(`compguru.${name}`, JSON.stringify(value));
  } catch {
    // It is only a convenience.
  }
}

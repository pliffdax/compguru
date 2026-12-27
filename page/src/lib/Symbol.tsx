/** `x12` and `c_{i−1}` are written with a lower index. */
export function Symbol({ name }: { name: string }) {
  const match =
    /^(?!RG\d)(\p{L}+)(?:_?(\d+)|_([a-z])|_\{([^}]+)\})?(['′″]?)(?:\^\{([^}]+)\})?$/u.exec(
      name,
    );
  if (!match) return <var>{name}</var>;
  const [, letters, digits, letter, braced, stroke, over] = match;
  const index = digits ?? letter ?? braced;
  // `S_{4}^{″}` and `S4″` are one name.
  const [prime, power] = /^['′″]+$/.test(over ?? "")
    ? [stroke + over, ""]
    : [stroke, over];
  return (
    <var>
      {letters}
      {prime.replace("'", "′")}
      {index && <sub>{index}</sub>}
      {power && <sup>{power}</sup>}
    </var>
  );
}

/** `x₃`: the number after a letter is its index, as on the drawing. */
export const lowered = (name: string) =>
  name.replace(/(?<=(?<![\p{L}\p{N}_])\p{L})\d{1,2}$/u, (index) =>
    index.replace(/\d/g, (d) => "₀₁₂₃₄₅₆₇₈₉"[Number(d)]),
  );

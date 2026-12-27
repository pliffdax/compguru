/** From the letters to the bar over them, in parts of their size. */
const rise = 0.15;

let brush: CanvasRenderingContext2D | null = null;

/** How high these letters stand over their line. */
function height(letters: string, part: Element) {
  brush ??= document.createElement("canvas").getContext("2d");
  if (!brush) return 0;
  const { fontStyle, fontWeight, fontSize, fontFamily } =
    getComputedStyle(part);
  brush.font = `${fontStyle} ${fontWeight} ${fontSize} ${fontFamily}`;
  return brush.measureText(letters).actualBoundingBoxAscent;
}

/**
 * The bars over a text of a drawing. The one of a font has a single height for
 * all letters: over a low `x` it is nearer to the line above.
 */
export function overline(text: SVGTextElement) {
  const tops = new Map<Element, number>();
  const topOf = (part: SVGTSpanElement) => {
    const bar = tops.get(part);
    if (bar !== undefined) return bar;
    const own = [...part.childNodes]
      .map((n) => (n.nodeType === Node.TEXT_NODE ? (n.textContent ?? "") : ""))
      .join("")
      .replace(/[\s\u200b]/g, "");
    return own && part.getNumberOfChars()
      ? part.getStartPositionOfChar(0).y - height(own, part)
      : Infinity;
  };
  const barred = [...text.querySelectorAll<SVGTSpanElement>("[data-bar]")];
  // From the inner ones out: a bar over another one stands higher.
  const places = barred.reverse().map((part) => {
    const all = [...part.querySelectorAll("tspan"), part].map(topOf);
    const size = parseFloat(getComputedStyle(part).fontSize);
    const y = Math.min(...all) - size * rise;
    tops.set(part, y);
    const last = part.getNumberOfChars() - 1;
    if (last < 0) return null;
    const from = part.getStartPositionOfChar(0).x;
    return { x1: from, y1: y, x2: part.getEndPositionOfChar(last).x, y2: y };
  });
  let line = text.nextElementSibling;
  for (const place of places.reverse()) {
    if (!line?.classList.contains("over")) return;
    for (const [name, value] of Object.entries(place ?? {}))
      line.setAttribute(name, String(+value.toFixed(2)));
    line = line.nextElementSibling;
  }
}

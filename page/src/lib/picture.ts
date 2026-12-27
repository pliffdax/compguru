import cyrillic from "@fontsource-variable/golos-text/files/golos-text-cyrillic-wght-normal.woff2?inline";
import latin from "@fontsource-variable/golos-text/files/golos-text-latin-wght-normal.woff2?inline";

import { overline } from "./overline";

const pad = 16;
/** Sharp in print, yet a large circuit still fits into memory. */
const density = 3;
const mostPixels = 40e6;
const longest = 16_000;

/** What a drawing takes from the style sheet, and what goes without saying. */
const inherited = {
  fill: "rgb(0, 0, 0)",
  stroke: "none",
  "stroke-width": "1px",
  "stroke-linecap": "butt",
  "stroke-linejoin": "miter",
  "stroke-dasharray": "none",
  "font-family": "",
  "font-size": "",
  "font-weight": "400",
  "text-anchor": "start",
  "paint-order": "normal",
};

/** Office programs know neither `color()` nor transparency inside a colour. */
function colour(value: string): [colour: string, opacity: number] {
  if (!/^(rgb|color)/.test(value)) return [value, 1];
  const [r, g, b, a = 1] = (value.match(/\d*\.?\d+(e-\d+)?/g) ?? []).map(
    Number,
  );
  const whole = value.startsWith("color") ? 255 : 1;
  const hex = [r, g, b].map((c) =>
    Math.round(c * whole)
      .toString(16)
      .padStart(2, "0"),
  );
  return [`#${hex.join("")}`, a];
}

/** The styles as attributes, which every program understands. */
function plain(copy: Element) {
  const looks = new Map<Element, Record<string, string>>();
  const drawn = [copy, ...copy.querySelectorAll("*:not(title)")];
  // The style sheet finds the parts by their classes, so all are read first.
  for (const part of drawn) {
    const style = getComputedStyle(part);
    looks.set(
      part,
      Object.fromEntries(
        [...Object.keys(inherited), "opacity"].map((name) => [
          name,
          style.getPropertyValue(name),
        ]),
      ),
    );
  }
  for (const part of drawn) {
    const { opacity, ...own } = looks.get(part) ?? {};
    const above = (part !== copy && looks.get(part.parentNode as Element)) || inherited; // prettier-ignore
    for (const [name, look] of Object.entries(own)) {
      if (look === above[name as keyof typeof inherited]) continue;
      const [value, opacity] = colour(look);
      part.setAttribute(name, value);
      if (opacity < 1)
        part.setAttribute(`${name}-opacity`, String(+opacity.toFixed(3)));
    }
    if (opacity !== "1") part.setAttribute("opacity", opacity);
    for (const { name } of [...part.attributes])
      if (/^(class|style|role|tabindex|aria-.*|data-.*)$/.test(name))
        part.removeAttribute(name);
  }
  // In print the light edge of a letter would cover the letter before it, so
  // the edges go under the whole text.
  for (const text of copy.querySelectorAll('text[paint-order="stroke"]')) {
    const edge = text.cloneNode(true) as Element;
    edge.setAttribute("fill", text.getAttribute("stroke") ?? "none");
    text.before(edge);
    for (const name of ["stroke", "stroke-width", "paint-order"])
      text.removeAttribute(name);
  }
}

export interface Picture {
  svg: string;
  width: number;
  height: number;
}

/**
 * The drawing as a file of its own: black on white whatever the window is, with
 * its font inside.
 */
export function standalone(drawing: SVGSVGElement): Picture {
  const copy = drawing.cloneNode(true) as SVGSVGElement;
  for (const only of copy.querySelectorAll("[data-screen]")) only.remove();
  // Without the frame around it a name stands at the end of its wire.
  for (const text of copy.querySelectorAll<SVGElement>("[data-alone]")) {
    const [x, anchor] = (text.dataset.alone ?? "").split(" ");
    text.setAttribute("x", x);
    if (anchor) text.style.textAnchor = anchor;
    text.style.fontWeight = "400";
  }
  for (const node of copy.querySelectorAll<SVGElement>("*"))
    for (const state of ["high", "chosen", "gap", "active", "dim"])
      node.removeAttribute(`data-${state}`);
  // A sheet is moved and enlarged on the screen and shows the signals there.
  for (const view of copy.querySelectorAll("[data-view]")) {
    view.removeAttribute("transform");
    for (const part of view.querySelectorAll("[data-value]"))
      part.removeAttribute("data-value");
  }
  // It takes its styles next to the original, before anything is painted.
  copy.style.colorScheme = "light";
  copy.style.setProperty("--sheet", "#fff");
  // Colour tells on the screen what is 1. Paper has one ink.
  copy.style.setProperty("--ink", "#000");
  copy.style.position = "absolute";
  drawing.after(copy);
  for (const text of copy.querySelectorAll("text")) overline(text);
  const box = copy.getBBox();
  plain(copy);
  copy.remove();

  const width = Math.ceil(box.width) + pad * 2;
  const height = Math.ceil(box.height) + pad * 2;
  const x = Math.floor(box.x) - pad;
  const y = Math.floor(box.y) - pad;
  copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  copy.setAttribute("width", String(width));
  copy.setAttribute("height", String(height));
  copy.setAttribute("viewBox", `${x} ${y} ${width} ${height}`);
  const make = (name: string) =>
    document.createElementNS("http://www.w3.org/2000/svg", name);
  const paper = make("rect");
  const place = { x, y, width, height, fill: "#ffffff" };
  for (const [name, value] of Object.entries(place))
    paper.setAttribute(name, String(value));
  copy.prepend(paper);
  // This font has no slanted letters.
  for (const text of copy.querySelectorAll("[font-style]"))
    text.removeAttribute("font-style");
  const style = make("style");
  style.textContent = [latin, cyrillic]
    .map(
      (data, i) =>
        `@font-face{font-family:"Golos Text Variable";font-weight:400 900;src:url(${data}) format("woff2");unicode-range:${i ? "U+400-4FF" : "U+0-2FF,U+2000-20FF"}}`,
    )
    .join("");
  copy.prepend(style);
  return { svg: new XMLSerializer().serializeToString(copy), width, height };
}

export async function png({ svg, width, height }: Picture): Promise<Blob> {
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();
  const scale = Math.min(
    density,
    Math.sqrt(mostPixels / (width * height)),
    longest / Math.max(width, height),
  );
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  canvas.getContext("2d")?.drawImage(image, 0, 0, canvas.width, canvas.height);
  return new Promise((done, fail) =>
    canvas.toBlob(
      (blob) => (blob ? done(blob) : fail(new Error("no picture"))),
      "image/png",
    ),
  );
}

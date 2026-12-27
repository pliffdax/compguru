/** A table of the page the way a word processor and a spreadsheet take it. */

const escape = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** Letters with their indices, and nothing else of the page. */
function html(node: Node): string {
  if (node instanceof Text) return escape(node.data);
  if (!(node instanceof Element)) return "";
  const inside = [...node.childNodes].map(html).join("");
  const tag = node.tagName.toLowerCase();
  return tag === "sub" || tag === "sup" ? `<${tag}>${inside}</${tag}>` : inside;
}

const border = "border:0.75pt solid;padding:1pt 5pt;text-align:center";

/** Has to be called by the click itself: WebKit asks for that. */
export async function copyTable(table: HTMLTableElement) {
  const rows = [...table.rows].map((row) => [...row.cells]);
  const rich = rows.map((cells) => {
    const all = cells.map((cell) => {
      const tag = cell.tagName.toLowerCase();
      return `<${tag} style="${border}">${html(cell)}</${tag}>`;
    });
    return `<tr>${all.join("")}</tr>`;
  });
  const simple = rows
    .map((cells) => cells.map((c) => c.textContent?.trim()).join("\t"))
    .join("\n");
  const whole = `<table style="border-collapse:collapse">${rich.join("")}</table>`;
  try {
    await navigator.clipboard.write([
      new ClipboardItem({
        "text/html": new Blob([whole], { type: "text/html" }),
        "text/plain": new Blob([simple], { type: "text/plain" }),
      }),
    ]);
  } catch {
    await navigator.clipboard.writeText(simple);
  }
}

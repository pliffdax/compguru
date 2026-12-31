/** Line icons of one size and one weight. */
const paths = {
  side: "M2.5 3.5h11v9h-11zM6.5 3.5v9",
  undo: "M6 3L2.5 6.5L6 10M3 6.5H10A3.5 3.5 0 0 1 10 13.5H7",
  redo: "M10 3L13.5 6.5L10 10M13 6.5H6A3.5 3.5 0 0 0 6 13.5H9",
  more: "M3.2 8h.01M8 8h.01M12.8 8h.01",
  start: "M4 3.5v9M12.5 3.5L6.5 8l6 4.5z",
  play: "M5 3.5l7.5 4.5L5 12.5z",
  pause: "M5.5 3.5v9M10.5 3.5v9",
  plus: "M8 3.5v9M3.5 8h9",
  minus: "M3.5 8h9",
  search: "M7 11.5a4.5 4.5 0 1 0 0-9a4.5 4.5 0 0 0 0 9zM10.3 10.3L13.5 13.5",
  // A drawing between the corners: all of it, and not the whole screen.
  fit: "M2.5 5V2.5H5M11 2.5h2.5V5M13.5 11v2.5H11M5 13.5H2.5V11M5.5 6h5v4h-5z",
  close: "M4 4l8 8M12 4l-8 8",
  up: "M8 13V3.5M4 7.5l4-4l4 4",
  down: "M8 3v9.5M4 8.5l4 4l4-4",
  opens: "M4 6l4 4l4-4",
  back: "M9.5 4L5.5 8l4 4",
  done: "M3.5 8.5l3 3l6-7",
  copy: "M5.5 5.5v-3h8v8h-3M2.5 5.5h8v8h-8z",
  doc: "M4 2.5h5.5L12.5 5.5v8H4zM6.5 8.5h4M6.5 11h4",
  save: "M2.5 2.5h8.5l2.5 2.5v8.5h-11zM5.5 2.5v3.5h4.5v-3.5M5 13.5v-4.5h6v4.5",
  // The theme: of the computer, light, dark.
  system: "M2.5 3h11v7.5h-11zM5.5 13.5h5",
  light:
    "M8 10.8a2.8 2.8 0 1 0 0-5.6a2.8 2.8 0 0 0 0 5.6zM8 1.5v1.2M8 13.3v1.2M1.5 8h1.2M13.3 8h1.2M3.4 3.4l.85.85M11.75 11.75l.85.85M3.4 12.6l.85-.85M11.75 4.25l.85-.85",
  dark: "M13.2 9.6A5.6 5.6 0 0 1 6.4 2.8a5.6 5.6 0 1 0 6.8 6.8z",
  apart: "M7 3.5H3.5v9h9V9M9.5 2.5h4v4M13.5 2.5L8 8",
  // A circuit as an element.
  chip: "M5 3.5h6v9h-6zM2.5 6h2.5M2.5 10h2.5M11 6h2.5M11 10h2.5",
  bin: "M3 4.5h10M6.5 4.5v-2h3v2M4.5 4.5l.6 9h5.8l.6-9",
  // A flowchart: a block, and a condition under it.
  flow: "M4.5 2.5h7v3h-7zM8 5.5v2M8 7.5l3.5 3l-3.5 3l-3.5-3z",
} as const;

export const Icon = ({ is }: { is: keyof typeof paths }) => (
  <svg className="icon-line" viewBox="0 0 16 16" aria-hidden>
    <path d={paths[is]} strokeWidth={is === "more" ? 2.4 : undefined} />
  </svg>
);

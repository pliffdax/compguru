/** How a leg is drawn, where it is not as usual. */
export interface Look {
  side?: "left" | "right";
  /** Free rows above it. */
  gap?: number;
  /** A line above it, and what is written under this line. */
  line?: string;
  circle?: boolean;
  slash?: boolean;
}
/** A signal of the circuit, and its leg if it has one. */
export interface Row {
  name: string;
  input: boolean;
  leg: boolean;
  look: Look;
}
/** A circuit as an element. Without a title its name is written there. */
export interface Face {
  title: string | null;
  /** What its author says of it. */
  note?: string;
  /** Where it lies in the library, from the outermost folder. */
  folder?: string[];
  legs: [string, Look][];
}

/** Free rows below the last leg that one can go to. */
const below = 3;

const usual = (row: Row) => (row.input ? "left" : "right");
export const sideOf = (row: Row) => row.look.side ?? usual(row);

export const faceOf = (
  title: string,
  rows: Row[],
  note = "",
  folder: string[] = [],
): Face => ({
  title: title.trim() || null,
  ...{ note, folder },
  legs: rows.filter((r) => r.leg).map((r) => [r.name, r.look]),
});

/** The row of each leg of one side. A line takes the row above its leg. */
function places(rows: Row[]): number[] {
  let next = 1;
  return rows.map(({ look }) => {
    const at = next + (look.gap ?? 0) + (look.line === undefined ? 0 : 1);
    next = at + 1;
    return at;
  });
}

const withLook = (row: Row, look: Look): Row => {
  const all: Look = { ...row.look, ...look };
  if (all.side === usual(row)) delete all.side;
  if (!all.gap) delete all.gap;
  if (all.line === undefined) delete all.line;
  if (!all.circle) delete all.circle;
  if (!all.slash) delete all.slash;
  return { ...row, look: all };
};

export const dressed = (rows: Row[], name: string, look: Look): Row[] =>
  rows.map((r) => (r.name === name ? withLook(r, look) : r));

/** The line above a leg goes along with it if no other leg is under it. */
function carried(rows: Row[], row: Row): string | undefined {
  const side = rows.filter((r) => r.leg && sideOf(r) === sideOf(row));
  const next = side[side.indexOf(row) + 1] as Row | undefined;
  const alone = !next || next.look.line !== undefined;
  return alone ? row.look.line : undefined;
}

/** The others close up. A line above the leg stays with those under it. */
function without(rows: Row[], row: Row): Row[] {
  const side = rows.filter((r) => r.leg && sideOf(r) === sideOf(row));
  const next = side[side.indexOf(row) + 1] as Row | undefined;
  const gap = (row.look.gap ?? 0) + (next?.look.gap ?? 0);
  return rows
    .filter((r) => r !== row)
    .map((r) =>
      r === next ? withLook(r, { gap, line: r.look.line ?? row.look.line }) : r,
    );
}

/** The leg goes away from the element, or comes back under the others. */
export function shown(rows: Row[], name: string, leg: boolean): Row[] {
  const row = rows.find((r) => r.name === name);
  if (!row || row.leg === leg) return rows;
  const plain = withLook(row, { gap: 0, line: undefined });
  const rest = row.leg ? without(rows, row) : rows.filter((r) => r !== row);
  return [...rest, { ...plain, leg }];
}

/** The leg goes to a row of a side. One that is there moves down. */
export function moved(
  rows: Row[],
  name: string,
  side: "left" | "right",
  at: number,
): Row[] {
  const row = rows.find((r) => r.name === name);
  if (!row?.leg) return rows;
  const rest = without(rows, row);
  const others = rest.filter((r) => r.leg && sideOf(r) === side);
  const all = places(others);
  const free = (all.at(-1) ?? 0) + 1;
  const line = carried(rows, row);
  const lines = line === undefined ? 0 : 1;
  const to = Math.min(Math.max(1, at - lines), free + below);
  const i = all.findIndex((place) => place >= to);
  const next = i < 0 ? undefined : others[i];
  const last = i < 0 ? free - 1 : i ? all[i - 1] : 0;
  const room = next?.look.gap ?? below;
  const mine: Look = { side, gap: Math.min(to - last - 1, room), line };
  let changed = next;
  if (next) {
    const lined = next.look.line !== undefined;
    const gap = next.look.gap ?? 0;
    if (to === all[i] && lined && !lines) {
      // It is the first under the line now.
      Object.assign(mine, { gap, line: next.look.line });
      changed = withLook(next, { gap: 0, line: undefined });
    } else {
      changed = withLook(next, {
        gap: Math.max(0, gap - (mine.gap ?? 0) - 1 - lines),
      });
    }
  }
  const put = withLook(row, mine);
  // Its place among all signals is that among those of its side.
  const place = next ? rest.indexOf(next) : rest.length;
  return [
    ...rest.slice(0, place),
    put,
    ...rest.slice(place).map((r) => (r === next ? (changed ?? r) : r)),
  ];
}

/** Where the leg is now. */
export function placeOf(rows: Row[], name: string) {
  const row = rows.find((r) => r.name === name);
  if (!row?.leg) return undefined;
  const side = rows.filter((r) => r.leg && sideOf(r) === sideOf(row));
  return { side: sideOf(row), at: places(side)[side.indexOf(row)] };
}

/** Where the drawing stands in its sheet and how large it is. */
export interface View {
  x: number;
  y: number;
  zoom: number;
}
/** The left, upper, right and lower edge on the screen. */
type Box = [number, number, number, number];
interface Sight {
  sheet: Box;
  /** The element that is chosen, with its legs. */
  own: Box;
  bar: Box | null;
  card: Box | null;
  /** Whether a part of it is out of the sheet or under its bar or its card. */
  hidden: boolean;
}

/** So much stays free around an element that is moved into sight. */
const margin = 14;

const boxOf = (e: Element): Box => {
  const { left, top, right, bottom } = e.getBoundingClientRect();
  return [left, top, right, bottom];
};

/**
 * The chosen element, its bar and its card as they stand now. Without its
 * `legs` only its frame has to be in sight.
 */
export function look(of: Element, legs: boolean): Sight | null {
  const part = of.querySelector(".part[data-chosen]");
  const seen = legs ? part : part?.querySelector(".body");
  if (!part || !seen) return null;
  const [bar, card] = [".placing", ".about"].map((name) => {
    const found = of.parentElement?.querySelector(name);
    return found ? boxOf(found) : null;
  });
  const sheet = boxOf(of);
  const it = boxOf(seen);
  const out = it.some((n, i) => (i < 2 ? n < sheet[i] : n > sheet[i]));
  const under = (b: Box | null) =>
    b !== null && [0, 1].every((k) => it[k] < b[k + 2] && it[k + 2] > b[k]);
  const hidden = out || under(bar) || under(card);
  return { sheet, own: boxOf(part), bar, card, hidden };
}

/**
 * The view in which the chosen element stands over its bar, and beside its
 * card or under it. It gets smaller if it is too large for such a place, but
 * if it would be smaller than `least` times what it is, nothing changes.
 */
export function clear(
  { sheet: [left, top, right, bottom], own, bar, card }: Sight,
  least: number,
  view: View,
): View {
  const low = bar ? bar[1] : bottom;
  const atLeft = card && card[0] - left < right - card[2];
  const places: Box[] = card
    ? [
        atLeft ? [card[2], top, right, low] : [left, top, card[0], low],
        [left, card[3], right, low],
      ]
    : [[left, top, right, low]];
  const long = [own[2] - own[0], own[3] - own[1]];
  const [best] = places
    .map((place) => {
      const room = [place[2] - place[0], place[3] - place[1]];
      const by = Math.min(1, room[0] / long[0], room[1] / long[1]);
      const [x, y] = [0, 1].map((k) => {
        const free = Math.min(margin, (room[k] - long[k] * by) / 2);
        const most = place[k + 2] - free - long[k] * by;
        return Math.max(place[k] + free, Math.min(own[k], most));
      });
      return { by, x, y, far: Math.hypot(x - own[0], y - own[1]) };
    })
    .sort((a, b) => b.by - a.by || a.far - b.far);
  const { by, x, y } = best;
  if (by < least) return view;
  return {
    x: x - left - (own[0] - left - view.x) * by,
    y: y - top - (own[1] - top - view.y) * by,
    zoom: view.zoom * by,
  };
}

/**
 * Where the person has left each circuit that they moved or enlarged, for as
 * long as the window is open. The others open as a whole.
 */
export const left = new Map<string, View>();

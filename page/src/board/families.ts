import type { Words } from "../lib/words";
import type { Own } from "./sheet";

/** One number in the name of an element: its inputs, digits or words. */
export interface Size {
  name: Words;
  start: number;
  min: number;
  max: number;
  /** Only powers of two. */
  double?: boolean;
  /** What a button adds, if it is not 1. */
  step?: number;
}
/** A leg that an element of this kind may have or not. */
export interface Extra {
  /** What the drawing calls it. */
  leg: string;
  for: Words;
}
/** Elements of one kind and of any size. */
export interface Family {
  id: string;
  name: Words;
  sign: string;
  /** Its output has a circle. */
  not?: boolean;
  /** Legs of its picture in the list, if they are not two and one. */
  legs?: readonly [left: number, right: number];
  key: (...sizes: number[]) => string;
  sizes: Size[];
  search?: string;
  extras?: Extra[];
}

const cs: Extra = {
  leg: "CS",
  for: ["Without a 1 here the output is off", "Без 1 тут вихід вимкнено"],
};
/** Their letters in a key are these, in this order. */
const letters = "lrudzs";
const controls: Extra[] = [
  { leg: "<", for: ["Shift to the left", "Зсув вліво"] },
  { leg: ">", for: ["Shift to the right", "Зсув вправо"] },
  { leg: "+1", for: ["Count up", "Додати 1"] },
  { leg: "-1", for: ["Count down", "Відняти 1"] },
  { leg: "R", for: ["Reset to zeros", "Скинути в нулі"] },
  { leg: "S", for: ["Set to ones", "Установити одиниці"] },
];
/** The legs of the registers that have a name of their own. */
const usualLegs = [
  ["store", "zs"],
  ["register", "lrzs"],
  ["counter", "udz"],
] as const;

const inputs = (start: number, max = 64): Size => ({
  name: ["inputs", "входів"],
  start,
  min: 2,
  max,
});
const digits = (start: number, max: number, min = 2): Size => ({
  name: ["digits", "розрядів"],
  start,
  min,
  max,
});
const cells = (start: number): Size => ({
  name: ["words", "слів"],
  start,
  min: 2,
  max: 4096,
  double: true,
});
const width = (start: number): Size => ({ ...digits(start, 32, 1) });

/** Elements under one heading of the list. */
export interface Group {
  id: string;
  name: Words;
  /** More words that mean all of them. */
  search?: string;
  families: Family[];
}
export const groups: Group[] = [
  {
    id: "gates",
    name: ["Gates", "Логічні"],
    search: "логічний елемент gate вентиль",
    families: [
      { id: "and", name: ["AND", "І"], sign: "&", key: (n) => `and${n}`, sizes: [inputs(2)], search: "кон’юнктор логічне множення", extras: [cs] },
      { id: "or", name: ["OR", "АБО"], sign: "1", key: (n) => `or${n}`, sizes: [inputs(2)], search: "диз’юнктор логічне додавання", extras: [cs] },
      { id: "inverter", legs: [1, 1], name: ["NOT", "НЕ"], sign: "1", not: true, key: () => "inverter", sizes: [], search: "інвертор заперечення" },
      { id: "nand", name: ["NAND", "І-НЕ"], sign: "&", not: true, key: (n) => `nand${n}`, sizes: [inputs(2)], extras: [cs] },
      { id: "nor", name: ["NOR", "АБО-НЕ"], sign: "1", not: true, key: (n) => `nor${n}`, sizes: [inputs(2)], extras: [cs] },
      { id: "parity", name: ["XOR", "Викл. АБО"], sign: "=1", key: (n) => (n === 2 ? "xor2" : `parity${n}`), sizes: [inputs(2)], search: "виключне exclusive or xor сума за модулем 2 нерівнозначність", extras: [cs] },
      { id: "xor", legs: [3, 2], name: ["Con\u00ADtrolled NOT", "Керо\u00ADваний НЕ"], sign: "=1", key: (n) => `xor${n}`, sizes: [digits(4, 32, 3)], search: "інвертор inverter обернений код" },
      { id: "and-or", legs: [4, 1], name: ["AND-OR", "І-АБО"], sign: "&1", key: (w, n) => `and-or-${w}x${n}`, sizes: [inputs(2, 8), { name: ["ANDs", "елементів І"], start: 2, min: 2, max: 16 }] },
      { id: "repeater", legs: [1, 1], name: ["Repeater", "Повто\u00ADрювач"], sign: "1", key: () => "repeater", sizes: [], search: "буфер третій стан z tri-state buffer" },
      { id: "generator", legs: [0, 1], name: ["Generator", "Генератор"], sign: "G", key: (n) => (n === 2 ? "generator" : `generator${n}`), sizes: [{ name: ["outputs", "виходів"], start: 1, min: 1, max: 8 }], search: "тактовий такти синхросигнал clock" },
    ],
  },
  {
    id: "flip-flops",
    name: ["Flip-flops", "Тригери"],
    search: "тригер trigger",
    families: [
      { id: "d", legs: [2, 2], name: ["D", "D"], sign: "D", key: () => "d", sizes: [], search: "д" },
      { id: "t", legs: [2, 2], name: ["T", "T"], sign: "T", key: () => "t", sizes: [], search: "т лічильний toggle" },
      { id: "rs", legs: [2, 2], name: ["RS", "RS"], sign: "RS", key: () => "rs", sizes: [], search: "рс" },
      { id: "jk", legs: [3, 2], name: ["JK", "JK"], sign: "JK", key: () => "jk", sizes: [] },
      { id: "d-latch", legs: [2, 2], name: ["D by level", "D за рівнем"], sign: "D", key: () => "d-latch", sizes: [], search: "д засувка" },
      { id: "rs-latch", legs: [2, 2], name: ["RS without clock", "RS без такту"], sign: "RS", key: () => "rs-latch", sizes: [], search: "рс асинхронний" },
    ],
  },
  {
    id: "registers",
    name: ["Registers and a counter", "Регістри й лічильник"],
    families: [
      { id: "store", legs: [3, 3], name: ["Register", "Регістр"], sign: "RG", key: (n) => `store${n}`, sizes: [digits(4, 32)], search: "рг", extras: controls },
      { id: "register", legs: [3, 3], name: ["Shift register", "Регістр зсуву"], sign: "RG", key: (n) => `register${n}`, sizes: [digits(4, 32)], search: "рг зсувний", extras: controls },
      { id: "counter", legs: [3, 3], name: ["Counter", "Лічильник"], sign: "RG", key: (n) => `counter${n}`, sizes: [digits(4, 32)], search: "ct ст реверсивний", extras: controls },
    ],
  },
  {
    id: "select",
    name: ["Selection", "Вибір"],
    families: [
      { id: "mux", legs: [4, 1], name: ["Multi\u00ADplexer", "Мульти\u00ADплексор"], sign: "MS", key: (n) => `mux${n}`, sizes: [{ ...inputs(4), double: true }], search: "mx селектор selector" },
      { id: "mux2x", legs: [4, 2], name: ["One of two words", "Одне з двох слів"], sign: "MS", key: (n) => `mux2x${n}`, sizes: [digits(4, 32, 1)], search: "мультиплексор multiplexer шина bus" },
      { id: "decoder", legs: [2, 4], name: ["Decoder", "Дешиф\u00ADратор"], sign: "DC", key: (n) => `decoder${n}`, sizes: [digits(3, 6, 1)], search: "дш декодер" },
      { id: "decoder-inv", legs: [2, 4], name: ["Decoder with NOT", "Дешиф\u00ADратор з НЕ"], sign: "DC", not: true, key: (n) => `decoder${n}-inv`, sizes: [digits(3, 6, 1)], search: "дш декодер інверсний" },
    ],
  },
  {
    id: "adders",
    name: ["Adders", "Суматори"],
    families: [
      { id: "half-adder", legs: [2, 2], name: ["Half adder", "Напів\u00ADсуматор"], sign: "SM", key: () => "half-adder", sizes: [], search: "hs суматор" },
      { id: "full-adder", legs: [3, 2], name: ["Full adder", "Повний суматор"], sign: "SM", key: () => "full-adder", sizes: [], search: "однорозрядний" },
      { id: "adder", legs: [4, 3], name: ["Adder", "Суматор"], sign: "SM", key: (n) => `adder${n}`, sizes: [digits(4, 32)], search: "см багаторозрядний" },
    ],
  },
  {
    id: "memory",
    name: ["Memory and buses", "Пам’ять і шини"],
    search: "запам’ятовувальний пристрій",
    families: [
      { id: "rom", legs: [3, 3], name: ["ROM", "ПЗП"], sign: "ROM", key: (w, n) => `rom${w}x${n}`, sizes: [cells(16), width(4)], search: "постійний мікрокоманди" },
      { id: "ram", legs: [4, 3], name: ["RAM", "ОЗП"], sign: "RAM", key: (w, n) =>
          w === 256 && n === 8 ? "ram256x8-separate" : `ram${w}x${n}`, sizes: [cells(16), width(4)], search: "оперативний" },
      { id: "ram-shared", legs: [3, 3], name: ["RAM on a bus", "ОЗП на шині"], sign: "RAM", key: (w, n) =>
          w === 256 && n === 8 ? "ram256x8" : `ram${w}x${n}-shared`, sizes: [cells(16), width(4)], search: "оперативний шина" },
      { id: "pla", legs: [3, 3], name: ["PLA", "ПЛМ"], sign: "PLM", key: (n, m) => (n === m ? `pla${n}` : `pla${n}x${m}`), sizes: [{ ...inputs(4, 32), min: 1 }, { name: ["outputs", "виходів"], start: 4, min: 1, max: 32 }], search: "програмована логічна матриця", extras: [cs] },
      { id: "buffer", legs: [3, 3], name: ["Bus buffer", "Шинний формувач"], sign: "BF", key: (n) => `buffer${n}`, sizes: [digits(4, 32)], search: "шина буфер" },
    ],
  },
]; // prettier-ignore

const families = groups.flatMap((g) => g.families);

export interface Known {
  family: Family;
  sizes: number[];
  /** Those of its extra legs that it has. */
  legs: string[];
}
/** A name without the places where the list may break it. */
export const whole = (name: string) => name.replaceAll("\u00AD", "");

/** The kind and the sizes behind a key such as `nand12` or `rom64x12`. */
function sized(key: string): Known | undefined {
  const numbers = key.match(/\d+/g)?.map(Number) ?? [];
  for (const family of families) {
    const { sizes } = family;
    const tries = [
      numbers,
      // `generator` has two outputs and `pla4` is as wide on both sides.
      ...(numbers.length < sizes.length ? [[...numbers, numbers[0] ?? 2]] : []),
      // `mux2x4` has a two in its name.
      numbers.slice(1),
    ];
    const found = tries.find(
      (n) => n.length === sizes.length && family.key(...n) === key,
    );
    if (found) return { family, sizes: found, legs: legsAs(family) };
  }
  return undefined;
}

/** Which of its extra legs an element has when nobody has said it. */
const legsAs = ({ id }: Family): string[] => {
  const usual = usualLegs.find(([name]) => name === id)?.[1] ?? "";
  if (id === "pla") return [cs.leg];
  return controls
    .filter((_, i) => usual.includes(letters[i]))
    .map((c) => c.leg);
};

/** The same with the legs that `nand3-cs` and `rg8-lz` have. */
export function known(key: string): Known | undefined {
  const register = /^rg(\d+)(?:-([lrudzs]+))?$/.exec(key);
  if (register) {
    const found = sized(`store${register[1]}`);
    const legs = controls.filter((_, i) => register[2]?.includes(letters[i]));
    return found && { ...found, legs: legs.map((c) => c.leg) };
  }
  if (key.endsWith("-cs")) {
    const plain = key.slice(0, -3);
    const found = sized(plain === "parity2" ? "xor2" : plain);
    return found && { ...found, legs: [cs.leg] };
  }
  if (key.endsWith("-always")) {
    const found = sized(key.slice(0, -7).replace(/^pla(\d+)x\1$/, "pla$1"));
    return found && { ...found, legs: [] };
  }
  return sized(key);
}

export function keyOf(
  family: Family,
  sizes: number[],
  legs: string[] = legsAs(family),
): string {
  const { id, extras } = family;
  const key = family.key(...sizes);
  if (!extras) return key;
  if (id === "pla") return legs.length ? key : `pla${sizes.join("x")}-always`;
  if (extras !== controls)
    return legs.length ? `${key.replace("xor2", "parity2")}-cs` : key;
  const has = [...letters].filter((_, i) => legs.includes(controls[i].leg));
  const word = has.join("");
  const usual = usualLegs.find(([, all]) => all === word)?.[0];
  if (usual) return `${usual}${sizes[0]}`;
  return `rg${sizes[0]}${word && "-"}${word}`;
}

/** `NAND 3` for one element, or the name that its author gave it. */
export function titleOf(
  key: string,
  library: Own[],
  t: (w: Words | string) => string,
): string {
  const own = library.find((o) => o.key === key);
  if (own) return own.name || own.shape.title || key;
  const found = known(key);
  if (!found) return key;
  const { family, sizes } = found;
  return [whole(t(family.name)), sizes.join("×")].filter(Boolean).join(" ");
}

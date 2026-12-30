import type { Words } from "../lib/words";
import type { Machine } from "./graph";

export const texts = {
  sheet: ["Graph of the automaton", "Граф автомата"],
  blocks: ["Blocks", "Блоки"],
  type: ["Type", "Тип"],
  triggers: ["Flip-flops", "Тригери"],
  delays: ["Delays", "Затримки"],
  afterClock: ["after C", "після C"],
  afterReset: ["after R", "після R"],
  mealy: ["Mealy", "Мілі"],
  moore: ["Moore", "Мура"],
  begin: ["Begin", "Початок"],
  end: ["End", "Кінець"],
  operation: ["Operation", "Операція"],
  condition: ["Condition", "Умова"],
  hint: [
    "A block goes after the one that is chosen. Pull a line from the dot of a block to another block.",
    "Блок стає після вибраного. Лінію тягніть від кружка блока до іншого блока.",
  ],
  signals: ["Signals", "Сигнали"],
  input: ["Input", "Вхід"],
  line: ["Line", "Лінія"],
  /** While the keyboard looks for the end of a line. */
  leads: [
    "To “%”. Arrows: another block, Enter: connect",
    "До «%». Стрілки – інший блок, Enter – з’єднати",
  ],
  atOne: ["at 1", "при 1"],
  atZero: ["at 0", "при 0"],
  remove: ["Delete", "Видалити"],
  steps: ["Transitions", "Переходи"],
  state: ["State", "Стан"],
  when: ["When", "Умова"],
  next: ["Next", "Далі"],
  out: ["Signals", "Сигнали"],
  functions: ["Functions", "Функції"],
  paths: ["Paths", "Шляхи"],
  whole: ["From the begin to the end", "Від початку до кінця"],
  circles: ["Circles", "Цикли"],
  morePaths: [
    "There are more of them. Only the first ones are here.",
    "Їх більше. Тут лише перші.",
  ],
  copyPaths: ["Copy the paths", "Скопіювати шляхи"],
  long: [
    "In place of … the formula is too long to be read.",
    "На місці … формула, задовга для читання.",
  ],
  shown: ["Panel", "Панель"],
  pull: [
    "Pull to make the panel wider or narrower",
    "Потягніть, щоб змінити ширину панелі",
  ],
  sets: ["Inputs of the flip-flops", "Входи тригерів"],
  form: ["Form", "Форма"],
  least: ["shortest", "мінімальні"],
  full: ["full", "повні"],
  rough: [
    "Shortened, but perhaps not the shortest.",
    "Скорочено, але, можливо, не до найкоротших.",
  ],
  clocked: [
    "The outputs take these values at the clock\u00a0C.",
    "Виходи набувають цих значень за фронтом\u00a0C.",
  ],
  copyFunctions: ["Copy the functions", "Скопіювати функції"],
  copySteps: ["Copy the transitions", "Скопіювати переходи"],
  tact: ["One tact: C goes to 0 and to 1", "Один такт: C стає 0, потім 1"],
  zoomIn: ["Zoom in", "Збільшити"],
  zoomOut: ["Zoom out", "Зменшити"],
  fit: ["Show all", "Показати все"],
} as const satisfies Record<string, Words>;

type Fault = Machine["faults"][number];

const faults: Record<string, (f: Fault, text: string) => Words> = {
  graph_no_begin: () => ["There is no begin.", "Немає початку."],
  graph_two_begins: () => ["There is more than one begin.", "Початків більше одного."], // prettier-ignore
  graph_open: ({ name }, text) =>
    name && !text
      ? [
          `Exit ${name} of a condition leads nowhere.`,
          `Вихід ${name} умови нікуди не веде.`,
        ]
      : name
        ? [
            `Exit ${name} of “${text}” leads nowhere.`,
            `Вихід ${name} умови «${text}» нікуди не веде.`,
          ]
        : text
          ? [
              `The block “${text}” leads nowhere.`,
              `Блок «${text}» нікуди не веде.`,
            ]
          : ["A block leads nowhere.", "Блок нікуди не веде."],
  graph_no_input: () => ["Write the input of the condition.", "Напишіть вхід в умові."], // prettier-ignore
  graph_inputs: ({ name = "" }) => [
    `A condition asks for one input, not for “${name}”.`,
    `Умова перевіряє один вхід, а не «${name}».`,
  ],
  graph_name: ({ name = "" }) => [
    `${name} is the name of a pin of every automaton. Take another one.`,
    `${name} – це вивід кожного автомата. Візьміть іншу назву.`,
  ],
  graph_both: ({ name = "" }) => [
    `“${name}” is an input and an output at once.`,
    `«${name}» водночас вхід і вихід.`,
  ],
  graph_large: () => [
    "The graph has more ways than an automaton can hold.",
    "Шляхів у графі більше, ніж вміщує автомат.",
  ],
  graph_alone: (_, text) =>
    text
      ? [
          `Nothing leads to the block “${text}”.`,
          `До блока «${text}» нічого не веде.`,
        ]
      : ["Nothing leads to a block.", "До блока нічого не веде."],
};

export const faultOf = (fault: Fault, text: string): Words =>
  faults[fault.code]?.(fault, text) ?? [fault.code, fault.code];

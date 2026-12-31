import { ui, type Words } from "../lib/words";
import type { ForAfdk } from "./api";
import type { Trouble } from "./run";

export const texts = {
  elements: ["Elements", "Елементи"],
  search: ["Find an element", "Знайти елемент"],
  noElement: [
    "No such element. Try “trigger”, “adder” or “&”.",
    "Такого елемента немає. Спробуйте «тригер», «суматор» або «&».",
  ],
  changeGraph: ["Change the graph", "Змінити граф"],
  signalName: ["Input or output", "Вхід або вихід"],
  dropLibrary: ["Take the library away", "Прибрати бібліотеку"],
  closed: [
    "This circuit is in a library. Its inputs can be changed here, and its drawing in the library itself.",
    "Це схема з бібліотеки. Тут можна змінювати входи, а креслення – лише в самій бібліотеці.",
  ],
  closedInside: [
    "You are inside of an element of “%”. The inputs can be changed here, and the drawing in its library.",
    "Ви всередині елемента зі схеми «%». Тут можна змінювати входи, а креслення – лише в бібліотеці.",
  ],
  stuck: ["The automaton cannot go.", "Автомат не піде."],
  path: ["Where this circuit is", "Де ця схема"],
  onGraph: [
    "This is an automaton: it has blocks of a graph and no elements.",
    "Це автомат: у ньому блоки графа, а не елементи.",
  ],
  brought: ["From AFDK libraries", "З бібліотек AFDK"],
  ourSize: ["not in AFDK", "немає в AFDK"],
  notInAfdk: [
    "AFDK has no element of this size. For AFDK it is put together from standard ones or goes to a library.",
    "В AFDK елемента такого розміру немає. Для AFDK його буде складено зі стандартних або записано в бібліотеку.",
  ],
  apart: ["In a window of its own", "Окремим вікном"],
  copyPicture: ["Copy as a picture", "Скопіювати рисунком"],
  sheet: ["Drawing", "Креслення"],
  steps: ["Steps", "Кроки"],
  undo: ["Undo", "Скасувати"],
  redo: ["Redo", "Повторити"],
  fit: ["Show all", "Показати все"],
  zoom: ["Zoom", "Масштаб"],
  zoomIn: ["Zoom in", "Збільшити"],
  zoomOut: ["Zoom out", "Зменшити"],
  openAfdk: ["Open AFDK file…", "Відкрити файл AFDK…"],
  saveAfdkFor: ["To go on with it in AFDK", "Щоб працювати далі в AFDK"],
  saveAfdk: ["Save for AFDK…", "Зберегти для AFDK…"],
  empty: [
    "Take an element from the list and put it here. Pull lines from its pins.",
    "Візьміть елемент зі списку й поставте сюди. Лінії тягніть від виводів.",
  ],
  placing: ["Chosen element", "Вибраний елемент"],
  more: [
    "Click to put more, Esc to finish",
    "Клацайте, щоб ставити ще. Esc\u00a0– готово",
  ],
  naming: [
    "Click a pin or a line to name its signal",
    "Натисніть вивід або лінію, щоб назвати сигнал",
  ],
  namingMore: [
    "Click the next pin, or Esc",
    "Натисніть наступний вивід або Esc",
  ],
  legHint: [
    "Pull a line from here. Two clicks on the pin: inversion",
    "Звідси тягніть лінію. Двічі клацніть вивід, щоб поставити інверсію",
  ],
  joining: [
    "Finish at a pin or a line, Esc drops it",
    "Закінчіть на виводі чи лінії, Esc скасує",
  ],
  goThere: [
    "Go to a pin, a line or an element with the arrows",
    "Стрілками перейдіть до виводу, лінії або елемента",
  ],
  enterBegins: ["Enter begins a line", "Enter\u00a0– почати лінію"],
  enterEnds: [
    "Enter ends the line, Esc drops it",
    "Enter\u00a0– закінчити лінію, Esc\u00a0– скасувати",
  ],
  enterChooses: ["Enter chooses it", "Enter\u00a0– вибрати"],
  enterNames: ["Enter names the signal", "Enter\u00a0– назвати сигнал"],
  help: [
    "Click a highlighted digit to change the input",
    "Натисніть виділену цифру, щоб змінити вхід",
  ],
  legend: [
    "A thick copper line is 1, a thin one is 0",
    "Товста мідна лінія\u00a0– 1, тонка\u00a0– 0",
  ],
  chosen: ["Chosen", "Вибрано"],
  chosenElements: ["Elements chosen", "Вибрано елементів"],
  chosenSignals: ["Signals chosen", "Вибрано сигналів"],
  remove: ["Delete", "Видалити"],
  name: ["Signal", "Сигнал"],
  nameHint: ["name", "ім’я"],
  inverted: ["inversion", "інверсія"],
  pins: ["pins", "виводи"],
  delays: ["delays", "затримки"],
  waves: ["Clock signal", "Синхросигнал"],
  output: ["Output", "Вихід"],
  low: ["time at 0", "тривалість 0"],
  high: ["time at 1", "тривалість 1"],
  phase: ["shift of the start", "зсув початку"],
  words: ["Contents", "Вміст"],
  wordsNow: ["Contents now (address: word)", "Вміст зараз (адреса: слово)"],
  address: ["addr.", "адр."],
  hex: ["hex", "hex"],
  wordsHint: [
    "Click a bit, or type 0 and 1. Words of a report can be pasted as they are.",
    "Натисніть на біт або набирайте 0 і 1. Слова зі звіту можна вставити як є.",
  ],
  products: ["Terms", "Терми"],
  wrongLine: ["Check line", "Перевірте рядок"],
  diagram: ["Diagram", "Діаграма"],
  table: ["Table", "Таблиця"],
  truth: ["Truth table", "Таблиця істинності"],
  tableHint: [
    "The marked row is on the inputs now. Click another one to try it.",
    "Виділено рядок, який зараз на входах. Натисніть інший, щоб подати його на схему.",
  ],
  views: ["Panels", "Панелі"],
  show: ["Show", "Показати"],
  toStart: ["To the start", "На початок"],
  play: ["Run", "Пуск"],
  pause: ["Stop", "Стоп"],
  settle: [
    "Wait for all elements after a change",
    "Чекати на всі елементи після зміни",
  ],
  modelling: ["Simulation…", "Моделювання…"],
  modellingFor: [
    "Delays and load of outputs",
    "Затримки й навантаження виходів",
  ],
  modellingTitle: ["Simulation", "Моделювання"],
  instant: ["Without delays", "Без затримок"],
  instantNow: ["no delays", "без затримок"],
  instantHint: [
    "Elements answer at once, so there are no false signals and no clock is too fast.",
    "Елементи відповідають миттєво: помилкових сигналів немає, і жоден генератор не зашвидкий.",
  ],
  pulses: ["Short pulses pass", "Короткі імпульси проходять"],
  pulsesHint: [
    "A gate lets a pulse through even if it is shorter than its delay.",
    "Елемент пропускає навіть імпульс, коротший за його затримку.",
  ],
  spread: ["Spread of delays, ± %", "Розкид затримок, ± %"],
  spreadHint: [
    "Real elements are a little faster or slower than written. The circuit has to work with any deviations.",
    "Справжні елементи трохи швидші або повільніші, ніж записано. Схема має працювати за будь-яких відхилень.",
  ],
  another: ["Other deviations", "Інші відхилення"],
  load: ["Inputs per output, at most", "Входів на один вихід, не більше"],
  loadHint: [
    "0 does not check the load.",
    "0\u00a0– навантаження не перевіряється.",
  ],
  clear: ["Clear", "Очистити"],
  signals: ["Signals…", "Сигнали…"],
  onDiagram: ["Signals on the diagram", "Сигнали на діаграмі"],
  inTable: ["Signals in the table", "Сигнали в таблиці"],
  time: ["Time", "Час"],
  moment: ["Moment", "Момент часу"],
  pullDiagram: [
    "Pull to make the diagram higher or lower",
    "Потягніть, щоб змінити висоту діаграми",
  ],
  pullTable: [
    "Pull to make the table wider or narrower",
    "Потягніть, щоб змінити ширину таблиці",
  ],
  word: ["Several signals as one number", "Кілька сигналів одним числом"],
  otherWord: ["others…", "інші…"],
  wordHint: [
    "RG[7..0] is RG7 to RG0. Or name them: a, b, c. Enter adds it.",
    "RG[7..0] – це від RG7 до RG0. Або перелічіть: a, b, c. Enter додає.",
  ],
  wrongWord: [
    "Not all of these signals are in the circuit.",
    "Не всі ці сигнали є у схемі.",
  ],
  set: ["Set", "Набір"],
  sets: ["Sets of inputs", "Набори входів"],
  addSet: ["One more set of inputs", "Ще один набір входів"],
  addSetFor: [
    "To try the circuit in another way and keep both",
    "Щоб перевірити схему інакше й зберегти обидва варіанти",
  ],
  renameSet: ["Rename the set…", "Перейменувати набір…"],
  removeSet: ["Delete the set", "Видалити набір"],
  tacts: ["Tacts", "Такти"],
  tact: ["Tact", "Такт"],
  nextTact: ["Next tact", "Наступний такт"],
  tactKey: ["One tact on (Space)", "На один такт далі (пробіл)"],
  tactHint: [
    "Click a digit in the last row to set an input for the next tact. The values are those at the end of a tact.",
    "Натисніть цифру в останньому рядку, щоб задати вхід на наступний такт. Значення записано на кінець такту.",
  ],
  tactShort: [
    "The circuit has too little time within a tact, so the values may be wrong. Give the generator longer times.",
    "За такт схемі бракує часу, тож значення можуть бути хибні. Збільште час генератора.",
  ],
  clock: ["The clock", "Тактовий генератор"],
  noSignals: [
    "Name the inputs and outputs, and their signals will be here.",
    "Підпишіть входи й виходи, і тут з’являться їхні сигнали.",
  ],
  diagramHint: [
    "Click to change the input from here on, or drag an edge",
    "Натисніть, щоб змінити вхід із цієї миті, або тягніть фронт",
  ],
  initial: ["Set the inputs and press Run", "Задайте входи й натисніть «Пуск»"],
  restless: [
    "?\u00a0– the signal does not settle.",
    "?\u00a0– сигнал не усталюється.",
  ],
  free: [
    "z\u00a0– all outputs on the line are off (third state).",
    "z\u00a0– усі виходи на лінії вимкнено (третій стан).",
  ],
  keeping: [
    "The circuit has memory: in the marked row its outputs keep the state from before.",
    "Схема має пам’ять: у виділеному рядку виходи зберігають попередній стан.",
  ],
  counting: ["Working it out…", "Обчислюємо…"],
  duplicate: ["Duplicate", "Зробити копію"],
  removeCircuit: ["Delete the circuit", "Видалити схему"],
  actions: ["More", "Ще"],
  copyDrawing: ["Copy the drawing", "Скопіювати схему"],
  copyDiagram: ["Copy the timing diagram", "Скопіювати діаграму"], // prettier-ignore
  copyDiagramFor: ["Enlarged: only the part in sight", "Збільшену: лише видимий відрізок"], // prettier-ignore
  saveDiagram: ["Save the diagram as PNG…", "Зберегти діаграму як PNG…"], // prettier-ignore
  step: ["Step", "Крок"],
  up: ["Up", "Вище"],
  down: ["Down", "Нижче"],
  done: ["Done", "Готово"],
  cancel: ["Cancel", "Скасувати"],
  drawing: ["Drawing", "Схема"],
  legs: ["Pins", "Виводи"],
  lacking: ["AFDK does not have these elements", "В AFDK немає цих елементів"],
  bySplit: ["Put together from standard ones", "Скласти зі стандартних"],
  bySplitHint: [
    "One .afp file, and an .afl library beside it only for what gates cannot replace.",
    "Один файл .afp, а бібліотека .afl поруч лише для того, що не замінити логічними елементами.",
  ],
  byLibrary: ["Keep whole, with a library", "Залишити цілими, з бібліотекою"],
  byLibraryHint: [
    "Two files, .afp and .afl. In AFDK first open the library: Tools, Library editor, Open. Without it AFDK stops with an error.",
    "Два файли, .afp і .afl. В AFDK спершу відкрийте бібліотеку: Tools, Library editor, Open. Без неї AFDK завершиться з помилкою.",
  ],
  libraryFirst: [
    "Files saved. In AFDK open the library first: Tools, Library editor, Open.",
    "Файли збережено. В AFDK спершу відкрийте бібліотеку: Tools, Library editor, Open.",
  ],
  lostWords: [
    "The project is open. Columns that join several signals into a word did not come over.",
    "Проєкт відкрито. Стовпці, що об’єднують кілька сигналів у слово, не перенеслися.",
  ],
  addedOne: ["Element added to the project", "Елемент додано в проєкт"],
  added: ["Elements added to the project", "Елементи додано в проєкт"],
} as const satisfies Record<string, Words>;

/** After the files are written: what else the person has to do. */
export function savedFor(
  title: string,
  { library, foreign, turned }: ForAfdk,
): Words {
  const [first, second] = library ? texts.libraryFirst : ui.fileSaved;
  const said: Words[] = [];
  if (foreign.length)
    said.push([
      `AFDK also needs the library with these elements: ${foreign.join(", ")}.`,
      `AFDK потрібна ще й бібліотека з цими елементами: ${foreign.join(", ")}.`,
    ]);
  const names = turned.map((name) => name || title).join(", ");
  if (names)
    said.push([
      `The flip-flops there are D and not RS: ${names}. Only their formulas are others.`,
      `Тригери там D, а не RS: ${names}. Інші лише їхні формули.`,
    ]);
  const end = library || !said.length ? "" : ".";
  return [
    [first + end, ...said.map((w) => w[0])].join(" "),
    [second + end, ...said.map((w) => w[1])].join(" "),
  ];
}

/** With a line that fits the element. */
export const termsHint = (line: string): Words => [
  `One term per line, for example ${line}.\nInputs: 1\u00a0– direct, 0\u00a0– inverted, “-”\u00a0– not needed.\nAfter the space, outputs: 1\u00a0– the term goes to this output.`,
  `Один терм у рядку, наприклад ${line}.\nВходи: 1\u00a0– прямий, 0\u00a0– із запереченням, «-»\u00a0– не потрібен.\nПісля пропуску виходи: 1\u00a0– терм іде на цей вихід.`,
];

export const delayNames: Record<string, Words> = {
  gate: ["delay", "затримка"],
  scale: ["delay ×", "затримка ×"],
  enable: ["enable", "дозвіл"],
  data: ["data", "дані"],
  output: ["output", "вихід"],
  set: ["set, reset", "установлення"],
  count: ["clock", "синхровхід"],
  select: ["select", "вибір"],
  read: ["read", "читання"],
  address: ["address", "адреса"],
};

const troubles: Record<string, (p: Trouble) => Words> = {
  unknown_element: ({ name }) => [
    `“${name}” is not known here, so it does not work. Add the library that has it.`,
    `«${name}» тут невідомий, тому не працює. Додайте бібліотеку, у якій він є.`,
  ],
  unknown_inside: ({ name }) => {
    const what = name && ` (“${name}”)`;
    const inside = name && ` («${name}»)`;
    return [
      `One of the elements has unknown parts inside${what}. Add the library that has them.`,
      `В одному з елементів є невідомі частини${inside}. Додайте бібліотеку, у якій вони є.`,
    ];
  },
  clash: ({ name, time }) => {
    const at = time ? ` (t = ${time})` : "";
    return [
      `Several outputs drive one line${name && ` ${name}`} against each other${at}.`,
      `Кілька виходів подають різне на одну лінію${name && ` ${name}`}${at}.`,
    ];
  },
  overload: ({ name }) => [
    `More inputs are connected to the output${name && ` ${name}`} than allowed.`,
    `До виходу${name && ` ${name}`} приєднано більше входів, ніж дозволено.`,
  ],
  too_many_events: ({ time }) => [
    `The circuit switches without end. It is shown up to t = ${time}.`,
    `Схема перемикається без кінця. Показано до t = ${time}.`,
  ],
  too_many_changes: ({ time }) => [
    `The signals change too often to draw them all. They are shown up to t = ${time}.`,
    `Сигнали змінюються надто часто, щоб накреслити все. Показано до t = ${time}.`,
  ],
  too_many_inputs: ({ name }) => [
    `A table takes up to 10 inputs, and here there are ${name}. Choose fewer signals.`,
    `Таблиця вміщує до 10 входів, а тут їх ${name}. Виберіть менше сигналів.`,
  ],
};
export const troubleOf = (p: Trouble): Words =>
  troubles[p.code]?.(p) ?? [p.code, p.code];

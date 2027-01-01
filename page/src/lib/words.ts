export type Language = "uk" | "en";
/** One text in English and Ukrainian. */
export type Words = readonly [en: string, uk: string];

export const languages: readonly { id: Language; name: string }[] = [
  { id: "uk", name: "Українська" },
  { id: "en", name: "English" },
];

export const say = (words: Words, language: Language) =>
  words[language === "en" ? 0 : 1];

export const ui = {
  fileSaved: ["File saved", "Файл збережено"],
  copyTable: ["Copy table", "Скопіювати таблицю"],
  copy: ["Copy", "Скопіювати"],
  copied: ["Copied", "Скопійовано"],
  notCopied: [
    "Not copied: the clipboard is not available",
    "Не скопійовано: буфер обміну недоступний",
  ],
  savePng: ["Save PNG…", "Зберегти PNG…"],
  saveSvg: ["Save SVG…", "Зберегти SVG…"],
  close: ["Close", "Закрити"],
} as const satisfies Record<string, Words>;

/** What a refusal means, with the way out. */
export const problems: Record<string, Words> = {
  file_write_failed: [
    "The file could not be written. Check free space and permissions, then try again.",
    "Не вдалося записати файл. Перевірте вільне місце та права, потім повторіть.",
  ],
  file_read_failed: [
    "The file could not be read.",
    "Не вдалося прочитати файл.",
  ],
  afdk_size: [
    "This circuit has more than 250 named signals, and AFDK has no room for them.",
    "У схемі понад 250 іменованих сигналів, стільки AFDK не вміщує.",
  ],
  afdk_editions: [
    "Two editions of one library are used here, and AFDK cannot tell them apart. This element is in both:",
    "Тут використано два видання однієї бібліотеки, і AFDK їх не розрізнить. Цей елемент є в обох:",
  ],
  afdk_library: [
    "This is a library of AFDK. Open a project, a file ending with .AFP.",
    "Це бібліотека AFDK. Відкрийте проєкт, файл із закінченням .AFP.",
  ],
  afdk_not_a_library: [
    "This is not a library of AFDK, a file ending with .AFL.",
    "Це не бібліотека AFDK, тобто не файл із закінченням .AFL.",
  ],
  afdk_damaged: [
    "This is not a file of AFDK 2.0, or it is damaged.",
    "Це не файл AFDK 2.0 або його пошкоджено.",
  ],
  afdk_text: [
    "AFDK cannot write one of the letters in this circuit.",
    "Одну з літер цієї схеми AFDK не вміє записати.",
  ],
  board_unknown_element: [
    "AFDK cannot get this circuit, because these elements are not known here:",
    "Для AFDK схему не записати, бо тут невідомі елементи:",
  ],
  board_size: [
    "The circuit is too large: up to 20,000 elements, lines and names.",
    "Схема завелика: до 20 000 елементів, ліній і назв.",
  ],
  board_place: [
    "Something stands too far from the middle of the sheet.",
    "Щось стоїть задалеко від середини аркуша.",
  ],
  board_time: [
    "A time or a delay is out of range: from 0 to 1,000,000.",
    "Час або затримка поза межами: від 0 до 1 000 000.",
  ],
  board_library_key: [
    "An element of the circuit has a name that belongs to a standard one.",
    "Елемент схеми має назву, яка належить стандартному.",
  ],
  board_depth: [
    "Circuits stand one inside another more than 8 times.",
    "Схеми вкладено одна в одну понад 8 разів.",
  ],
  project_foreign: [
    "This is not a project of Comp Guru.",
    "Це не проєкт Comp Guru.",
  ],
  project_other: [
    "This .cg file belongs to another program, not to Comp Guru.",
    "Цей файл .cg належить іншій програмі, а не Comp Guru.",
  ],
  project_newer: [
    "A newer Comp Guru has made this project. Update the program to open it.",
    "Цей проєкт створено в новішій версії Comp Guru. Оновіть програму, щоб його відкрити.",
  ],
  project_damaged: ["The project is damaged:", "Проєкт пошкоджено:"],
  project_element: [
    "The project has an element that this program does not know:",
    "У проєкті є елемент, якого ця програма не знає:",
  ],
  project_size: ["The project is too large.", "Проєкт завеликий."],
  project_circle: [
    "A circuit cannot have itself inside:",
    "Схема не може містити саму себе:",
  ],
  project_taken: [
    "This file is open as another project:",
    "Цей файл відкрито як інший проєкт:",
  ],
  project_missing: ["The project is closed.", "Проєкт закрито."],
  circuit_changed: [
    "The circuit was changed in another window meanwhile. Here is how it is now.",
    "Схему тим часом змінили в іншому вікні. Тепер вона така.",
  ],
  circuit_used: [
    "The circuit stays: these have it inside:",
    "Схема лишається, бо її містять:",
  ],
  circuit_last: [
    "A project has at least one circuit.",
    "У проєкті має бути хоча б одна схема.",
  ],
  circuit_note: [
    "The description or the folder is too long.",
    "Опис або папка задовгі.",
  ],
  graph_missing: [
    "The graph of this automaton cannot be read: its library is damaged.",
    "Граф цього автомата не прочитати: його бібліотека пошкоджена.",
  ],
  graph_large: ["The graph is too large.", "Граф завеликий."],
  circuit_no_legs: [
    "Name the inputs and outputs of this circuit first:",
    "Спершу підпишіть входи й виходи цієї схеми:",
  ],
  clip_library: [
    "What was copied has elements of a library that this project does not have. Add the library first.",
    "У скопійованому є елементи бібліотеки, якої в цьому проєкті немає. Спершу додайте її.",
  ],
  library_itself: [
    "This is the same project. It cannot be a library of itself.",
    "Це той самий проєкт. Він не може бути бібліотекою самого себе.",
  ],
  library_empty: [
    "There are no elements in it: no circuit has names at its inputs and outputs.",
    "У ньому немає елементів: у жодній схемі не підписано входи й виходи.",
  ],
  library_circle: [
    "This library has the project itself inside:",
    "Усередині цієї бібліотеки є сам проєкт:",
  ],
  library_depth: [
    "Libraries lie one inside another more than 8 times.",
    "Бібліотеки вкладено одна в одну понад 8 разів.",
  ],
  library_version: [
    "The project has this very version with other contents. The author has to give the new one another number:",
    "У проєкті вже є ця версія, але з іншим вмістом. Автор має дати новій інший номер:",
  ],
  library_used: [
    "The library stays: its elements are in",
    "Бібліотека лишається, бо її елементи є у схемах:",
  ],
  library_foreign: [
    "This is not a library of Comp Guru. Its files end in .cglib.",
    "Це не бібліотека Comp Guru. Її файли мають закінчення .cglib.",
  ],
  library_damaged: ["The library is damaged:", "Бібліотеку пошкоджено:"],
  library_size: ["The library is too large.", "Бібліотека завелика."],
  library_newer: [
    "This library is for a newer Comp Guru. Update the program first.",
    "Ця бібліотека для новішої версії Comp Guru. Спершу оновіть програму.",
  ],
  library_inside_itself: [
    "The library has itself inside:",
    "Бібліотека містить саму себе:",
  ],
  plugins_missing: [
    "This library is not installed any more.",
    "Цю бібліотеку вже видалено.",
  ],
  plugin_missing: [
    "The plugin asks for another one that its library does not have:",
    "Плагіну потрібен інший, якого немає в його бібліотеці:",
  ],
  plugin_reaches_out: [
    "A plugin of this library wants more than to calculate, so it is not taken:",
    "Плагін із цієї бібліотеки хоче більшого, ніж обчислювати, тому його не взято:",
  ],
  plugin_broken: [
    "The plugin has a fault and gives no answer. Its author can help.",
    "Плагін має помилку й не дає відповіді. Допомогти може його автор.",
  ],
  plugin_slow: [
    "The plugin took too long and was stopped. Try a smaller task.",
    "Плагін рахував задовго, тому його зупинено. Спробуйте меншу задачу.",
  ],
  plugin_answer: [
    "The plugin has given an answer that cannot be shown. For its author:",
    "Плагін дав відповідь, яку не можна показати. Для його автора:",
  ],
  plugin_question: ["The question is too long.", "Запитання задовге."],
  plugin_field: [
    "The plugin does not take this value:",
    "Плагін не приймає цього значення:",
  ],
  plugin_circle: [
    "The plugins ask each other without an end.",
    "Плагіни без кінця запитують один одного.",
  ],
  plugin_circuit: [
    "The circuit of the plugin does not do what the plugin says:",
    "Схема від плагіна працює не так, як він каже:",
  ],
  plugin_press: [
    "The plugin may do this only right after you press something in it.",
    "Плагін може зробити це лише одразу після натискання в ньому.",
  ],
  plugin_busy: [
    "Too fast. Wait a few seconds and press again.",
    "Зашвидко. Зачекайте кілька секунд і натисніть ще раз.",
  ],
  plugin_many: [
    "The plugin asks too much at once.",
    "Плагін ставить забагато запитань одразу.",
  ],
  plugin_made: [
    "The plugin has given a circuit that the program does not understand. Its author can help.",
    "Плагін дав схему, якої програма не розуміє. Допомогти може його автор.",
  ],
  plugin_file: [
    "A plugin may save only svg, png, txt, csv and json files, up to 32 MB and with an ordinary name.",
    "Плагін може зберігати лише файли svg, png, txt, csv і json, до 32 МБ і зі звичайною назвою.",
  ],
  plugin_alone: [
    "The window that this plugin was opened from is closed. Open the plugin from your project again.",
    "Вікно, з якого відкрито цей плагін, закрито. Відкрийте плагін зі свого проєкту ще раз.",
  ],
  library_missing: [
    "The project does not have this library any more.",
    "Цієї бібліотеки в проєкті вже немає.",
  ],
  library_closed: [
    "This circuit is in a library and is changed there.",
    "Це схема з бібліотеки, змінювати її можна лише там.",
  ],
  version_wrong: [
    "A version is three numbers, for example 1.0.0.",
    "Версія – це три числа, наприклад 1.0.0.",
  ],
  version_old: [
    "The project has changed since the last version. The new one has to be greater than",
    "Після останньої версії проєкт змінився. Нова має бути більша за",
  ],
  clip_circuits: [
    "Circuits of another project cannot be pasted. Copy without them.",
    "Схеми іншого проєкту вставити не можна. Скопіюйте без них.",
  ],
  generator_stands: [
    "This generator stands still: both of its times have to be more than 0.",
    "Цей генератор стоїть: обидва його часи мають бути більші за 0.",
  ],
  fault: [
    "The program made a mistake here. The circuit is safe. Please report the fault.",
    "Тут програма помилилася. Схема ціла. Повідомте, будь ласка, про помилку.",
  ],
  transport: [
    "The program does not answer. Start it again.",
    "Програма не відповідає. Запустіть її ще раз.",
  ],
};

/** Refusals that name what they are about. */
const naming = new Set([
  "board_unknown_element",
  "afdk_editions",
  "project_damaged",
  "project_element",
  "project_circle",
  "project_taken",
  "circuit_used",
  "circuit_no_legs",
  "library_circle",
  "library_version",
  "library_used",
  "library_damaged",
  "library_inside_itself",
  "plugin_missing",
  "plugin_reaches_out",
  "plugin_field",
  "plugin_circuit",
  "plugin_answer",
  "library_empty",
  "version_old",
]);

export const explain = (
  code: string,
  field: string,
  t: (words: Words) => string,
): string => {
  const words = problems[code] ?? problems.fault;
  if (!naming.has(code) || !field) return t(words);
  // It may come out of a file, which is not to speak in the name of the program.
  const short = field.length > 100 ? `${field.slice(0, 99)}…` : field;
  return `${t(words)} ${short}`;
};

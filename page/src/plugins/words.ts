import type { Words } from "../board";

export const texts = {
  title: ["Plugins", "Плагіни"],
  add: ["Add a file…", "Додати файл…"],
  nothing: [
    "A plugin calculates something, and what comes out can become a circuit of your project. Plugins and ready circuits come in .cglib files.",
    "Плагін щось обчислює, а результат може стати схемою вашого проєкту. Плагіни й готові схеми лежать у файлах .cglib.",
  ],
  broken: ["Cannot be read:", "Не вдалося прочитати:"],
  close: ["Close", "Закрити"],
  cancel: ["Cancel", "Скасувати"],
  install: ["Install", "Установити"],
  update: ["Update", "Оновити"],
  same: [
    "It is installed already, just as it is in the file.",
    "Уже встановлено, такий самий, як у файлі.",
  ],
  older: ["The file has an older version.", "У файлі старіша версія."],
  version: ["Version", "Версія"],
  author: ["Author", "Автор"],
  licence: ["Licence", "Ліцензія"],
  unknown: ["not said", "не вказано"],
  plugins: ["Plugins", "Плагіни"],
  blocks: ["Circuits", "Схеми"],
  inside: ["Libraries inside", "Бібліотеки всередині"],
  safe: [
    "A plugin cannot reach your files, your projects or the network. It knows only what you type into its fields.",
    "Плагін не має доступу до ваших файлів, проєктів і мережі. Він знає лише те, що ви введете в його поля.",
  ],
  more: ["About the library", "Про бібліотеку"],
  drop: ["Remove", "Видалити"],
  dropSure: [
    "Remove “%” from the program? Circuits that are in projects already stay.",
    "Видалити «%» з програми? Схеми, які вже є в проєктах, залишаться.",
  ],
  busy: ["Calculating…", "Обчислюю…"],
  range: ["From % to #", "Від % до #"],
  elements: ["elements:", "елементів:"],
  checked: [
    "Checked: it does what its table says.",
    "Перевірено: схема працює за таблицею.",
  ],
  addCircuit: ["Add the circuit", "Додати схему"],
  added: ["The circuit is added", "Схему додано"],
  block: [
    "Ready circuits. They become elements of your project.",
    "Готові схеми. Вони стануть елементами вашого проєкту.",
  ],
  addBlock: ["Add to the project", "Додати до проєкту"],
  only: [
    "This library has nothing to open. Its plugins are for other plugins.",
    "У цій бібліотеці нема чого відкрити. Її плагіни потрібні іншим плагінам.",
  ],
  noProject: ["Open a project first.", "Спершу відкрийте проєкт."],
} as const satisfies Record<string, Words>;

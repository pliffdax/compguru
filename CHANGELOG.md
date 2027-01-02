# Changes

## 0.0.9 (2 January 2027)

- Plugins: they calculate, and what comes out can become a circuit of the project. "Plugins" on the start screen and
  in the menu of the project takes a library, a `.cglib` file with plugins and ready circuits. A plugin has no files and
  no network, and is stopped when it takes too long. How to write one is in `docs/plugins.md`.
- The first one is the Gray code, `plugins/gray`: the words, the steps, the table and the circuit.
- A plugin that draws more than that has a page of its own, in a window of its own. It can reach nothing but its own tool,
  and gives circuits to the project that it was opened from. The code wheel in `plugins/gray` is one: it shows
  what the sensors read on the border of two numbers, in Gray code and in binary.
- On Linux the libraries that talk to the desktop, zbus and zvariant, are without their known faults.

## 0.0.8 (31 December 2026)

- On Windows the program no longer hangs when it is started again while its first window still opens.
- Starting the program again brings its window to the front.
- A new block of a graph finds its place without a block being chosen: it comes before the end, and all
  lines that led there lead to it.
- A block is dragged from the list to the sheet. Let go on a line it goes into the line, and on a block
  it comes after it. A block that nothing leads to goes into a line in the same way.
- A line of a graph is pulled by its arrow: to another block, or to an empty place, which takes it away.
  Escape puts back what the hand holds.
- The text of a block is written in the block: two clicks on it, or one on an empty block.
- The lines of a condition begin at any two of its three lower corners. In a new one the line at 0 goes on
  below it. The beginning of a line is dragged to a free corner, or to the other exit, and then the two
  lead where the other one did. Files with such conditions are of format 5.
- The blocks of a condition stand at its left, at its right or under it. While a block is held near a
  condition its places are shown, each with its digit, and the line begins at the side of the place where
  the block is let go. A block that is there already changes its side in the same way.
- Lines that lead to one block no longer run together right at the exit of one of them.
- A block that has its lines changes its place when it is dragged onto a line or onto a block, and what
  was before and after it joins. No line goes aslant, and no block comes to lie on another one.
- An automaton is drawn or tried, by one switch over the sheet. While it is drawn there are only the graph
  and its blocks. While it is tried its inputs stand in the conditions and at the left, and a list shows
  tact by tact the state, the inputs and the outputs. The transitions, the functions and the paths are
  beside this list. The flip-flops are chosen at the functions, and the delays in "Simulation…".
- The formulas of an automaton are also made for RS flip-flops. Where S and R can both be 1 the program says
  so. AFDK gets such an automaton with D ones. Files with it are of format 5.
- "Run" of an automaton gives its clock by itself, and the graph shows the way of the last tact. "Anew"
  begins again. If the graph has a fault, "Run" and "Tact" say which one.
- The name of the project leads to the start screen, and unsaved work waits there. It is renamed in the
  menu.
- Inside of an element a line above the drawing says where it is, and leads back.
- The value of an input that stands right at an element no longer covers the names of its pins.
- The words of a memory come to rest on whole rows.

## 0.0.7 (30 December 2026)

- Lines of a graph are drawn with the keyboard: Tab goes from a block to its exits, Enter takes the line,
  arrows or Tab choose the block, Enter connects. Delete takes a line away.
- What is wrong with a graph is no longer hidden by the strip of the block that is chosen.

## 0.0.6 (30 December 2026)

- Automata are drawn as graphs: a new kind of circuit with operations, conditions and an end, of Mealy
  or of Moore. The program makes the states and the transitions, says what is wrong with the graph,
  shows the state tact by tact, and puts the automaton into other circuits like any element.
- For each automaton there are the formulas of its outputs and of its flip-flops, D, T or JK: with one
  product for each transition, and as short as they can be. A transition shows its way on the graph,
  and all paths from the begin to the end and all circles are listed.
- AFDK gets an automaton with its graph, and the graph of an automaton out of AFDK can be changed here:
  "Change the graph". It becomes a circuit of the project, where R leads it to the first state and the
  first rising edge of C is its first step; in AFDK R only holds the outputs, and C that is 1 from the
  start is a step already.
- An element has a description and lies in a folder: "Look of the element…". They come from libraries of
  AFDK and go back there. The lists of circuits and elements stand by folders.
- "Short pulses pass" in the simulation: a gate lets through a pulse that is shorter than its delay, as
  AFDK does without its filter.
- Undo no longer takes the pins from a circuit that was put into another one after that step.
- A circuit gets a look of its own as an element: "Look of the element…" in its menu. Pins are dragged
  to any place and to the other side, or hidden. A pin can have a circle, a slash and a line above it
  with the name of a group, and the element can have a title of its own.
- An automaton out of a library of AFDK works. Before, it was read and stood still.
- On Windows the installer removes the old "CompGuru" first, so `.cg` files keep opening.

## 0.0.5 (28 December 2026)

- Files for Windows and Linux under the new name; 0.0.4 had only macOS. Nothing else changed.

## 0.0.4 (28 December 2026)

- The name is written as two words: Comp Guru. Projects and settings stay as they are.
- On macOS and Windows the new version is installed beside the old one. Remove "CompGuru" by hand.

## 0.0.3 (28 December 2026)

- Libraries: circuits of one project are elements in another one. "Add a library…" in the menu of the
  project takes a `.cg` file and keeps a copy of it, so the project still opens on any computer.
- A newer file of the same library says first what it changes in your circuits. Undo brings the old
  one back.
- "Save as a library…" writes a file for others with a version, an author and a licence.
- A register can have any of the control legs: shifts, +1, -1, R and S. A gate can have a CS and with it
  a third state, and a PLA can do without its CS.
- Elements out of a library of AFDK are offered in all circuits of the project.
- A RAM that nobody has written holds ones, as in AFDK, and not zeros.
- Comp Guru 0.0.2 cannot open a project that has a library, a version, one of the new control legs, or
  was begun from an example in 0.0.3. All other projects open in both.
- The name of a signal in a circuit out of AFDK no longer lies on an element, on another name or on
  the line of another signal where there is a free place beside it.
- The sheet stays where it is while you name one leg after another in a circuit that has just opened.
- A line at the W of a register, and at other legs like it, stays there when the register gets another
  size.
- A circuit that was put into another one is not in the hand once more when a third one opens, and
  Esc puts it down on Windows as well.
- A circuit that you moved or enlarged is found so when you come back to it.
- A button for 100 units of time.
- The program says its version and looks for a newer one, only when you press it.
- Each of two circuits side by side has a cross that gives the window to the other one.
- Undo goes on past the moment when a circuit inside of another one got other inputs or outputs.

## 0.0.2 (28 December 2026)

- The contents of a memory are a table: the address, the number, and the bits under the names of
  the signals they go to. The word that is read now is underlined. Words can be pasted from a report.
- A circuit out of AFDK starts with ones at its inputs, as it does there. Before, a memory switched
  on by such an input stayed off.
- AFDK shows every signal of our circuit in its table and diagram at once.
- Registers work as in AFDK in three more cases: they start with ones, a reset that leaves at the
  moment of the clock still holds, and an input pressed at t = 0 finds a circuit at rest. Eleven
  microprogram units were run in both programs, and every leg was equal.

## 0.0.1 (27 December 2026)

- Projects with several circuits in one `.cg` file.
- Tabs, two circuits side by side, several windows; all run at once.
- A circuit can be an element of another circuit.
- AFDK's projects and libraries open; circuits can be saved for it.
- The timing diagram and the truth table in windows of their own.
- Unsaved work comes back after the program has ended by itself.
- Long runs, with a stop.
- Tact by tact: set the inputs, press Space, and a row with the new state appears.
- Several signals as one number: `RG[7..0]` in the diagram and in the tables.
- Several sets of inputs for a circuit. All rows of an AFDK file come over as sets.
- A run without delays.
- Examples on the start screen: an adder, a counter, an automaton, a false signal and its filter.
- An element is put again and again until Esc. A name is written where the signal stands.
- The diagram and the table are pulled to the size you want.
- A picture of the timing diagram, whole or only the part in sight.
- Ukrainian and English, a light and a dark theme.

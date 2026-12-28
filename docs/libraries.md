# Libraries

Any project can be a library for others: its circuits become elements there. A library holds no
program, so you can open one from a stranger.

## Use one

1. In the menu of the project: **Add a library…**, and choose the `.cg` file.
2. Its elements stand in the list on the left under the name of the library. Put them like any other.

The project gets a copy, so it opens on any computer. Two clicks on an element show what is inside. Its
inputs can be tried there; the drawing is changed in the library itself.

A library goes with the sign beside its name, unless a circuit uses it.

**An `.AFL` of AFDK** is chosen in the same place. Its elements go into the circuit that is open, and
only there.

## Update one

Add the newer file in the same way. You see what changes in your circuits: legs that go or come, elements
that are gone or changed inside. **Update** changes all circuits at once. Undo, in any circuit
with these elements, brings the old one back everywhere.

A line stays on its leg, because legs are known by an ID and not by name. Where a leg is gone, the line
ends where it was.

## Make one

Draw circuits and name their inputs and outputs. That is all: the file of the project can be added to
another one at once, and again after each change.

To give it to others: **Save as a library…** in the menu of the project. It asks for a version, the author
and a licence, and writes one file. To be listed here, open a pull request with a link to it.

| Change | Next after 1.2.0 |
| --- | --- |
| a repair | 1.2.1 |
| a new element or leg | 1.3.0 |
| something is gone or means something else | 2.0.0 |

A file under a version that the project has already, but with other contents, is refused. Work that goes
on after a version was saved has no version until the next one, so its author can try it freely.

**Known libraries:** none yet.

## Libraries in libraries

A library may use others. They lie inside of it and are looked for only there. So two libraries may
bring two versions of a third, and both work.

## Later

- The elements of an `.AFL` for all circuits of the project.
- Elements with a behaviour of their own, as WebAssembly without files or network.

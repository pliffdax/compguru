/** What lies in a folder, by the names of the folders from the outermost one. */
interface Lying {
  folder?: string[];
}
const sign = " / ";

export const written = (folder: string[] = []): string => folder.join(sign);
/** `Counters / BCD` as folders one inside of another. */
export const folderOf = (text: string): string[] =>
  text
    .split("/")
    .map((part) => part.trim())
    .filter(Boolean);

/**
 * All of them by their folders, which stand in the order in which they come.
 * What lies in none is first.
 */
export function byFolder<T extends Lying>(
  all: T[],
): { folder: string; all: T[] }[] {
  const folders = new Map<string, T[]>([["", []]]);
  for (const one of all) {
    const name = written(one.folder);
    folders.set(name, [...(folders.get(name) ?? []), one]);
  }
  return [...folders]
    .map(([folder, all]) => ({ folder, all }))
    .filter((f) => f.all.length > 0);
}

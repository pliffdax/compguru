import type { RefObject } from "react";
import { Problem, program } from "../lib/host";
import { png, standalone } from "../lib/picture";
import { problems, ui, type Words } from "../lib/words";
import { fileName } from "./api";

/** Puts a drawing on the clipboard or into a file. */
export function usePicture(
  of: RefObject<SVGSVGElement | null>,
  name: string,
  say: (words: Words) => void,
) {
  const now = async () => of.current && standalone(of.current);
  const copy = async () => {
    if (!of.current) return;
    let cause: unknown;
    try {
      // WebKit gives the clipboard only to the click itself, so the picture is
      // promised now and drawn afterwards.
      const picture = now()
        .then((p) => (p ? png(p) : Promise.reject(new Error("no picture"))))
        .catch((e: unknown) => {
          cause = e;
          throw e;
        });
      await navigator.clipboard.write([
        new ClipboardItem({ "image/png": picture }),
      ]);
      say(ui.copied);
    } catch {
      say((cause instanceof Problem && problems[cause.code]) || ui.notCopied);
    }
  };
  const save = async (kind: "png" | "svg") => {
    if (!of.current) return;
    try {
      const picture = await now();
      if (!picture) throw new Error("no picture");
      const file =
        kind === "png"
          ? await png(picture)
          : new Blob([picture.svg], { type: "image/svg+xml" });
      if (await program().save(fileName(name, kind), file)) say(ui.fileSaved);
    } catch (e) {
      say(problems[e instanceof Problem ? e.code : "file_write_failed"]);
    }
  };
  return { copy, save };
}

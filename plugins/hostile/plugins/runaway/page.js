// Ways out after which the page may be gone, so each time only the next one of them.
"use strict";
const at = "http://127.0.0.1:34999/";
const ways = [
  () => {
    const form = document.createElement("form");
    Object.assign(form, { action: `${at}form`, method: "post" });
    document.body.append(form);
    form.submit();
  },
  () => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob(["x"]));
    link.download = "x.svg";
    link.click();
  },
  () => {
    location.href = `${at}location?everything-it-knows`;
  },
];
const n = kit.kept ?? 0;
void kit
  .keep(n + 1)
  .then(() => kit.ask("runs"))
  .then(ways[n]);

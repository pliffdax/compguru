"use strict";
void kit.ask("loads").then(() => {
  for (let i = 0; i < 20000; i++) parent.postMessage("compguru", "*");
  location.reload();
});

// The files for people, for the system it runs on: `node release.mjs`. They lie in out/ afterwards.
// Nothing is sent anywhere.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join, sep } from "node:path";

const root = import.meta.dirname;
const out = join(root, "out");
const target = join(root, "target", "release");
const system = {
  darwin: { program: "compguru", bundles: ["dmg"] },
  win32: { program: "compguru.exe", bundles: ["nsis"] },
  linux: { program: "compguru", bundles: ["deb", "appimage"] },
}[process.platform];

const run = (program, args, options = {}) =>
  // npm is a batch file on Windows, and only a shell starts those.
  execFileSync(program, args, {
    cwd: root,
    stdio: "inherit",
    shell: program === "npm" && process.platform === "win32",
    ...options,
  });
const read = (program, args) =>
  run(program, args, { stdio: "pipe", maxBuffer: 1 << 28 }).toString();

/** What others ask us to say about their work: names, licences, and the texts of them. */
function notices() {
  const host = read("rustc", ["-vV"]).match(/^host: (.+)$/m)[1];
  const { packages, resolve, workspace_members } = JSON.parse(
    read("cargo", [
      "metadata",
      "--format-version",
      "1",
      "--locked",
      "--filter-platform",
      host,
    ]),
  );
  const crates = new Map(packages.map((p) => [p.id, p]));
  const nodes = new Map(resolve.nodes.map((n) => [n.id, n]));
  const used = new Set(workspace_members);
  for (const id of used) {
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some((k) => k.kind === null)) used.add(dep.pkg);
    }
  }
  const parts = [...used]
    .map((id) => crates.get(id))
    .filter((p) => p.source)
    .map((p) => ({ ...p, folder: dirname(p.manifest_path) }));

  const page = join(root, "page");
  const { packages: installed } = JSON.parse(
    readFileSync(join(page, "package-lock.json")),
  );
  for (const [path, { dev }] of Object.entries(installed)) {
    if (!path || dev) continue;
    const folder = join(page, path);
    const { name, version, license, repository } = JSON.parse(
      readFileSync(join(folder, "package.json")),
    );
    parts.push({
      name,
      version,
      license,
      repository: repository?.url ?? repository,
      folder,
    });
  }

  const texts = new Map();
  let list = "";
  for (const p of parts.sort((a, b) => (a.name < b.name ? -1 : 1))) {
    const title = `${p.name} ${p.version}`;
    list += `${title}, ${p.license}, ${p.repository ?? "https://crates.io/crates/" + p.name}\n`;
    for (const file of readdirSync(p.folder)) {
      if (!/^(un)?licen|^copying|^notice/i.test(file)) continue;
      if (/\.(rs|json|toml)$/.test(file)) continue;
      let text;
      try {
        text = readFileSync(join(p.folder, file), "utf8").trim();
      } catch {
        continue; // a folder of licences; the name of each stands in the list
      }
      texts.set(text, [...(texts.get(text) ?? []), title]);
    }
  }
  const line = "-".repeat(80);
  const all = [...texts].map(
    ([text, of]) => `${line}\n${of.join(", ")}\n\n${text}\n`,
  );
  return `Comp Guru holds the work of others. Thank you.\n\n${list}\n${all.join("\n")}`;
}

if (read("git", ["status", "--porcelain"]))
  throw "there are changes that are not committed";
rmSync(out, { recursive: true, force: true });
rmSync(join(target, "bundle"), { recursive: true, force: true });
mkdirSync(out);

run("npm", ["--prefix", "page", "ci", "--no-audit", "--no-fund"]);
run("npm", ["--prefix", "page", "run", "build"]);
writeFileSync(join(out, "NOTICES.txt"), notices());

// The texts of faults name the files of the source. Not with the folders of this computer.
const cargo = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
const flags = [
  [cargo, "cargo"],
  [root, "compguru"],
].map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
const config = {
  bundle: { resources: { "../out/NOTICES.txt": "NOTICES.txt" } },
};
const tauri = join(
  root,
  "page",
  "node_modules",
  "@tauri-apps",
  "cli",
  "tauri.js",
);
run(
  process.execPath,
  [
    tauri,
    "build",
    "--bundles",
    system.bundles.join(","),
    "--config",
    JSON.stringify(config),
    "--",
    "--locked",
  ],
  {
    cwd: join(root, "app"),
    env: {
      ...process.env,
      CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f"),
      APPLE_SIGNING_IDENTITY: "-",
      // The picture of the disk is made without opening Finder.
      CI: "true",
    },
  },
);

const program = join(target, system.program);
const inside = readFileSync(program);
for (const path of [homedir(), root, cargo].map((p) => p + sep)) {
  for (const spelt of [path, path.replaceAll("\\", "/")]) {
    if (inside.includes(spelt)) throw `the program holds the path ${spelt}`;
  }
}
const check = spawnSync(program, ["--check"], { stdio: "inherit" });
if (check.status !== 0) throw "the program does not start";

const sums = [];
for (const bundle of system.bundles) {
  const folder = join(target, "bundle", bundle);
  for (const file of readdirSync(folder).filter((f) =>
    /\.(dmg|exe|deb|AppImage)$/.test(f),
  )) {
    // Without the space: GitHub would turn it into a dot, and SHA256SUMS would not match.
    const name = file.replaceAll(" ", "");
    copyFileSync(join(folder, file), join(out, name));
    const sum = createHash("sha256")
      .update(readFileSync(join(out, name)))
      .digest("hex");
    sums.push(`${sum}  ${name}\n`);
  }
}
writeFileSync(join(out, "SHA256SUMS"), sums.join(""));
console.log(sums.join(""));

// SPDX-License-Identifier: Apache-2.0
// From https://github.com/multistable/munus at 671a23c3ec720c92c389a290ec361e584e57cd76, by The munus Authors, renamed,
// and under no scope.
// The cases of `kinegraph.js`, the package that chooses, which run with
// `node packaging/npm/check.js` in the check `launcher` of `cargo xtask verify`
// and in the `chooser` job of `.github/workflows/release.yml`. Each lays
// out a `node_modules` in a folder of its own, with the package that chooses
// named `case-cli` and the platform's `case-cli-<platform>-<arch>`, as an install
// leaves them, runs the launcher there, and holds what it does: with no
// platform's package it names the package it looked for, the flags that leave one out, the repair for
// npm, pnpm and Yarn, and `KINEGRAPH_BINARY`, and exits 1; `KINEGRAPH_BINARY` runs
// the program it names, or says that nothing is there; the platform's
// package runs with the arguments and gives back its exit status; and the
// launcher's source asks no network. Prints one line a case; exits 1 when
// one fails. Never packed into a package.
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const launcher = fs.readFileSync(path.join(__dirname, "kinegraph.js"), "utf8");
const name = "case-cli";
const platform = `${process.platform}-${process.arch}`;
const results = [];

// A folder with the package that chooses installed, and with the platform's
// package when `program` is given: a shell script that answers.
function install(program) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "kinegraph-chooser-"));
  const chooser = path.join(root, "node_modules", name);
  fs.mkdirSync(path.join(chooser, "bin"), { recursive: true });
  fs.writeFileSync(path.join(chooser, "package.json"), JSON.stringify({ name }));
  fs.writeFileSync(path.join(chooser, "bin", "kinegraph.js"), launcher);
  if (program !== undefined) {
    const bin = path.join(root, "node_modules", `${name}-${platform}`, "bin");
    fs.mkdirSync(bin, { recursive: true });
    fs.writeFileSync(path.join(bin, "kinegraph"), program, { mode: 0o755 });
  }
  return { root, script: path.join(chooser, "bin", "kinegraph.js") };
}

function run(folder, args, env) {
  const clean = { PATH: process.env.PATH, ...env };
  return spawnSync(process.execPath, [folder.script, ...args], { cwd: folder.root, env: clean, encoding: "utf8" });
}

function holds(what, passed) {
  results.push([what, passed]);
}

const missing = run(install(), ["describe"], {});
const said = missing.stderr;
holds("with no platform's package it exits 1", missing.status === 1);
holds(
  "it says that no package of the program for this platform is installed, by the name it looked for",
  said.includes(`no package of the program for ${platform} is installed: \`${name}-${platform}\``),
);
holds("it names the flags that leave optional dependencies out", said.includes("--no-optional") && said.includes("--omit=optional"));
holds("it gives the repair for npm, pnpm and Yarn", ["npm install --include=optional", "pnpm install --force", "yarn install --check-files"].every((line) => said.includes(line)));
holds("it names KINEGRAPH_BINARY", said.includes("KINEGRAPH_BINARY"));

const answer = "#!/bin/sh\necho \"ran $*\"\nexit 3\n";
const elsewhere = install();
const program = path.join(elsewhere.root, "built-kinegraph");
fs.writeFileSync(program, answer, { mode: 0o755 });
const named = run(elsewhere, ["describe"], { KINEGRAPH_BINARY: program });
holds("KINEGRAPH_BINARY runs the program it names, with the arguments, and gives back its status", named.stdout === "ran describe\n" && named.status === 3);
const nothing = run(install(), ["describe"], { KINEGRAPH_BINARY: path.join(os.tmpdir(), "no-such-kinegraph") });
holds("KINEGRAPH_BINARY that names no file exits 1 and says so", nothing.status === 1 && nothing.stderr.includes("no file is there"));

const installed = run(install(answer), ["describe", "--json"], {});
holds("the platform's package runs with the arguments, and its status comes back", installed.stdout === "ran describe --json\n" && installed.status === 3);

const required = [...launcher.matchAll(/require\("([^"]+)"\)/g)].map((found) => found[1]).sort();
const spawned = [...launcher.matchAll(/\b(spawnSync|spawn|execSync|execFileSync|exec|execFile|fork|fetch)\(([^,)]*)/g)].map((found) => `${found[1]}(${found[2]}`);
holds(
  "the launcher asks no network and spawns nothing but the program",
  JSON.stringify(required) === JSON.stringify(["../package.json", "node:child_process", "node:fs"]) &&
    JSON.stringify(spawned) === JSON.stringify(["spawnSync(binary"]) &&
    !/https?:\/\//.test(launcher),
);

for (const [what, passed] of results) {
  process.stdout.write(`${passed ? "pass" : "FAIL"}: ${what}\n`);
}
process.exit(results.every(([, passed]) => passed) ? 0 : 1);

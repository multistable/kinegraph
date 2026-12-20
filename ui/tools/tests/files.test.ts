// SPDX-License-Identifier: Apache-2.0
// The design system as the repository holds it: its generated files current, the canvas's
// stylesheet the one signed off, and its leaves, links and IDs whole.
import { readdirSync, readFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test } from "vitest";

import { DESIGN, generate, GENERATED, leaves, look, textOf } from "../src/files.ts";
import { idFaults, leafFaults, linkFaults } from "../src/leaves.ts";

const ROOT = new URL("../../../", import.meta.url);
const outcome = await generate(ROOT);
const written = outcome.kind === "written" ? outcome.files : [];

/** Returns the path, from the repository's root, of every file under a folder of it. */
function under(folder: string): string[] {
  return readdirSync(new URL(folder, ROOT), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => relative(fileURLToPath(ROOT), join(entry.parentPath, entry.name)));
}

/**
 * The committed generated files are what their sources write now.
 *
 * Scenario: every generated file is written again from the committed sources.
 *
 * Expected behavior:
 * - the sources are taken, and the canvas's design tokens and stylesheet and the three pages are
 *   written;
 * - each is the committed file, byte for byte.
 */
test("the committed generated files are what their sources write", () => {
  const stale = written.filter(({ path, text }) => textOf(ROOT, path) !== text);

  expect(outcome.kind).toBe("written");
  expect(written.map(({ path }) => path)).toEqual(Object.values(GENERATED));
  expect(stale.map(({ path }) => path)).toEqual([]);
});

/**
 * The canvas's stylesheet, written from the code, is the one that the system canvas was signed off with.
 *
 * Scenario: the generated `kinegraph.css` is compared with the system canvas's own copy.
 *
 * Expected behavior:
 * - they are equal, byte for byte.
 */
test("the generated sheet is the signed-off one, byte for byte", () => {
  const sheet = written.find(({ path }) => path === GENERATED.sheet)?.text;
  const signedOff = textOf(ROOT, `${DESIGN}/canvases/system/ds/kinegraph/kinegraph.css`);

  expect(sheet === signedOff).toBe(true);
});

/**
 * The checks look at the repository as it is: a path that it holds, as it spells it, exists, and its
 * text is read; one that it does not hold is neither, nor one outside it, nor one spelt in another
 * case, which a laptop's file system may find.
 *
 * Scenario: the index of design rules is looked at, and by a path through `.` and `..` that stays
 * inside, and the design system's folder with its closing `/`; then a page beside the index that
 * does not exist, the UI's hub by a path that leaves the repository and comes back into it, the
 * README and a test file each spelt in other cases, a path through a file, and the hub's path
 * written from the file system's root.
 *
 * Expected behavior:
 * - the index exists by both paths, and the folder exists; the index's text is the committed one;
 * - none of the others exists, or has a text.
 */
test("the checks look at the repository as it is", () => {
  const seen = look(ROOT);
  const others = [
    `${DESIGN}/gone.md`,
    `../${basename(fileURLToPath(ROOT))}/ui/AGENTS.md`,
    "ui/Design-System/README.md",
    "ui/tools/tests/Files.test.ts",
    "ui/AGENTS.md/x",
    "/ui/AGENTS.md",
  ];

  expect([
    seen.exists(GENERATED.rulesPage),
    seen.exists(`ui/./tools/../design-system/${basename(GENERATED.rulesPage)}`),
    seen.exists(`${DESIGN}/`),
    seen.read(GENERATED.rulesPage),
  ]).toEqual([true, true, true, readFileSync(new URL(GENERATED.rulesPage, ROOT), "utf8")]);
  expect(others.map((path) => [seen.exists(path), seen.read(path)])).toEqual(
    others.map(() => [false, undefined]),
  );
});

/**
 * Every leaf is whole: within its cap, opening with what it covers, which exists, every `###`
 * heading a design rule's, its IDs its own, each design rule held by a test that exists or by a
 * reader.
 *
 * Scenario: the committed leaves are read and checked.
 *
 * Expected behavior:
 * - there are ten leaves and 40 design rules;
 * - there is no fault.
 */
test("every leaf is whole", () => {
  const read = leaves(ROOT);

  expect([read.length, read.flatMap(({ rules }) => rules).length]).toEqual([10, 40]);
  expect(leafFaults(read, look(ROOT))).toEqual([]);
});

/**
 * Every link of the design system's pages, and of the UI's hub, leads to a file.
 *
 * Scenario: every Markdown file under `ui/design-system/`, and `ui/AGENTS.md`, is read for links.
 *
 * Expected behavior:
 * - the README, the index and the sign-off record are among them;
 * - no link leads to a file that does not exist.
 */
test("every link leads to a file", () => {
  const pages = [...under(`${DESIGN}/`).filter((path) => path.endsWith(".md")), "ui/AGENTS.md"];

  const faults = pages.flatMap((path) =>
    linkFaults(path, readFileSync(new URL(path, ROOT), "utf8"), look(ROOT)),
  );

  expect(pages).toEqual(
    expect.arrayContaining([
      `${DESIGN}/README.md`,
      GENERATED.rulesPage,
      `${DESIGN}/canvases/system/sign-off.md`,
    ]),
  );
  expect(faults).toEqual([]);
});

/**
 * Every design rule's ID that a file of the design system names is held by a leaf.
 *
 * Scenario: every text file under `ui/design-system/`, the boards among them, is read for IDs.
 *
 * Expected behavior:
 * - the README, a leaf and every board of the system canvas are among them;
 * - no file names an ID that no leaf holds.
 */
test("every ID that the design system names is a design rule's", () => {
  const known = new Set(leaves(ROOT).flatMap(({ rules }) => rules.map(({ id }) => id)));
  const files = under(`${DESIGN}/`).filter((path) => /\.(?:md|html|css|json)$/u.test(path));

  const faults = files.flatMap((path) =>
    idFaults(path, readFileSync(new URL(path, ROOT), "utf8"), known),
  );

  expect(files).toEqual(
    expect.arrayContaining([`${DESIGN}/README.md`, `${DESIGN}/foundations/colour.md`]),
  );
  expect(files.filter((path) => path.startsWith(`${DESIGN}/canvases/system/S`))).toHaveLength(18);
  expect(faults).toEqual([]);
});

// SPDX-License-Identifier: Apache-2.0
// The design system as the repository holds it: its generated files current, the canvas's
// stylesheet the one signed off, and its leaves and IDs whole; and what the boards are drawn with,
// refused in a repository with no table or no stylesheet.
import { readdirSync, readFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { format, resolveConfig } from "prettier";
import { expect, test } from "vitest";

import {
  boards,
  DESIGN,
  drawnWith,
  generate,
  GENERATED,
  leaves,
  repository,
  textOf,
} from "../src/files.ts";
import { idFaults, leafFaults } from "../src/leaves.ts";
import { read as readTable } from "../src/table.ts";
import { holding, ROOT, rooted, TABLE } from "./helpers/repository.ts";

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
 * - the sources are taken, and the canvas's design tokens and stylesheet, the three pages, and the
 *   page's stylesheet and list of the kit's parts are written;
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

/** Returns a stylesheet from its first font face on, each face's source said alike, as Prettier lays it out. */
async function butTheFaces(sheet: string): Promise<string> {
  const faces = sheet.slice(sheet.indexOf("@font-face"));
  const alike = faces.replaceAll(/src: url\([^)]*\) format\([^)]*\);/gu, "src: local(face);");
  const options = await resolveConfig(new URL(GENERATED.pageSheet, ROOT));
  return format(alike, { ...options, parser: "css" });
}

/**
 * The page's stylesheet is the canvas's, but for its head and the faces' sources, which are the
 * design system's font files.
 *
 * Scenario: the committed page's stylesheet and the canvas's, each from its first font face on, are
 * laid out alike with each face's source said alike; then the page's sources are read.
 *
 * Expected behavior:
 * - the two are equal;
 * - the page names four faces, each a file of the design system's `fonts/` that exists.
 */
test("the page's sheet is the canvas's, but for the faces' sources", async () => {
  const page = readFileSync(new URL(GENERATED.pageSheet, ROOT), "utf8");
  const canvas = readFileSync(new URL(GENERATED.sheet, ROOT), "utf8");
  const files = [...page.matchAll(/src: url\("\.\.\/(fonts\/[^"]+)"\)/gu)].map(([, file]) => file);

  expect(await butTheFaces(page)).toBe(await butTheFaces(canvas));
  expect(files.map((file) => textOf(ROOT, `${DESIGN}/${file}`) !== undefined)).toEqual([
    true,
    true,
    true,
    true,
  ]);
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
 * - the canvases' folder names its two leaves and its three canvases;
 * - none of the others exists, or has a text, or names anything.
 */
test("the checks look at the repository as it is", () => {
  const seen = repository(ROOT);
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
  expect(seen.names(`${DESIGN}/canvases`).toSorted()).toEqual([
    "departures.md",
    "drawing.md",
    "run",
    "runs",
    "system",
  ]);
  expect(others.map((path) => [seen.exists(path), seen.read(path), seen.names(path)])).toEqual(
    others.map(() => [false, undefined, []]),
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
 * - there are twelve leaves and 46 design rules;
 * - there is no fault.
 */
test("every leaf is whole", () => {
  const read = leaves(ROOT);

  expect([read.length, read.flatMap(({ rules }) => rules).length]).toEqual([12, 46]);
  expect(leafFaults(read, repository(ROOT))).toEqual([]);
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

/**
 * A repository with no table or no stylesheet is refused, and says each that does not exist.
 *
 * Scenario: the system is read in a small repository with neither, with the stylesheet alone, with
 * the table alone, and with both, the table one that is refused.
 *
 * Expected behavior:
 * - with both missing, it is refused with a reason for each, the table's first;
 * - with one missing, it is refused with that one's reason alone;
 * - with both, it is refused with each reason that the table is refused.
 */
test("a repository with no table or no stylesheet is refused, and says each that does not exist", () => {
  const roots = [holding({}), holding({ [GENERATED.sheet]: "" }), holding({ [TABLE]: "{}" })];

  const said = roots.map((root) => drawnWith(rooted(root)));
  const refused = drawnWith(rooted(holding({ [TABLE]: "{}", [GENERATED.sheet]: "" })));

  expect(said).toEqual([
    {
      kind: "refused",
      faults: [`\`${TABLE}\` does not exist`, `\`${GENERATED.sheet}\` does not exist`],
    },
    { kind: "refused", faults: [`\`${TABLE}\` does not exist`] },
    { kind: "refused", faults: [`\`${GENERATED.sheet}\` does not exist`] },
  ]);
  expect(refused.kind).toBe("refused");
  expect(refused).toEqual(readTable("{}"));
});

/**
 * Every board of every canvas is read, by its path, whatever its name and its canvas's name hold.
 *
 * Scenario: a small repository holds a canvas whose name holds `,`, `:`, `%` and a space, with a
 * board whose name holds `%`, `#`, `?` and a space; a canvas `small` with two boards and a file
 * that is no board; and a board beside the canvases, in no canvas.
 *
 * Expected behavior:
 * - each board of a canvas is read whole, by the path that the repository spells;
 * - the file that is no board, and the board in no canvas, are not read.
 */
test("every board of every canvas is read, whatever its name holds", () => {
  const canvases = `${DESIGN}/canvases`;
  const root = holding({
    [`${canvases}/a, b: c%/100% #1?.dc.html`]: "odd",
    [`${canvases}/small/b.dc.html`]: "b",
    [`${canvases}/small/a.dc.html`]: "a",
    [`${canvases}/small/notes.md`]: "no board",
    [`${canvases}/loose.dc.html`]: "in no canvas",
  });

  const read = boards(rooted(root))
    .toSorted((one, other) => one.path.localeCompare(other.path))
    .map(({ path, text }) => [path, text]);

  expect(read).toEqual([
    [`${canvases}/a, b: c%/100% #1?.dc.html`, "odd"],
    [`${canvases}/small/a.dc.html`, "a"],
    [`${canvases}/small/b.dc.html`, "b"],
  ]);
});

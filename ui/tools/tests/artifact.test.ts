// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's files: what they hold, how a leaf is shown there, the index that
// keeps the page's own fields, the hash by which a published copy is told stale, the cover, and
// the program that prints the hashes or writes the files.
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";

import { expect, test } from "vitest";

import {
  artifact,
  type Change,
  hash,
  hashes,
  type Part,
  shown,
  type Sources,
  TAGLINE,
  TITLE,
} from "../src/artifact.ts";
import { cover } from "../src/cover.ts";
import { artifactSources } from "../src/files.ts";
import { holding, ROOT, rooted, run, taking } from "./helpers/repository.ts";

const KIT = new URL("ui/design-system/canvas/kit/", ROOT);
const CHANGE: Change = { at: "2026-12-19T18:00:00Z" };
const COVER = cover(TITLE, TAGLINE);

/** Returns the text of a file of the artifact, or an empty text where it has none. */
function text(parts: readonly Part[], path: string, encoding: BufferEncoding = "utf8"): string {
  return Buffer.from(parts.find((part) => part.path === path)?.body ?? "").toString(encoding);
}

/** Returns the sources with the first leaf's text changed by one character. */
function changedLeaf(sources: Sources): Sources {
  const [first, ...others] = sources.leaves;
  return {
    ...sources,
    leaves: [{ path: first?.path ?? "", body: `${String(first?.body)}.` }, ...others],
  };
}

/**
 * The artifact holds its readme, every leaf, the canvas's design tokens and stylesheet, the fonts
 * and the cover, and lists them.
 *
 * Scenario: the artifact is built from the repository, with no live index.
 *
 * Expected behavior:
 * - the readme opens with the system's name and its one line, then the drawing leaf;
 * - the leaves are sections, the kit's leaf a part's guide, and no generated page is among them;
 * - the canvas's stylesheet is the generated one, byte for byte, and the fonts come with their licences;
 * - the cover comes after what it shows, then `sync.json`, which lists every file and holds the
 *   hash, of 16 hex digits, and the index last, of the page's third form, made new, with no group
 *   and no group of assets;
 * - the index says that Claude made the change, through Claude Code, and never through CI.
 */
test("the artifact holds its readme, the leaves, the stylesheet, the fonts and the cover", () => {
  const parts = artifact(artifactSources(ROOT), CHANGE);
  const paths = parts.map(({ path }) => path);

  const sheet = Buffer.from(text(parts, "kinegraph.css", "latin1"), "latin1");

  expect(text(parts, "README.md")).toMatch(
    /^# kinegraph\n\nThe design tokens[^\n]*\n\n## Drawing a board\n/u,
  );
  expect(paths).toEqual(
    expect.arrayContaining([
      "foundations/colour.md",
      "patterns/graph.md",
      "words/words.md",
      "components/Kit/README.md",
      "fonts/B612-Regular.ttf",
      "fonts/OFL-B612.txt",
    ]),
  );
  expect(
    paths.filter((path) => /tokens\.md|parts\.md|design-rules\.md|drawing\.md/u.test(path)),
  ).toEqual([]);
  expect(Buffer.compare(sheet, readFileSync(new URL("kinegraph.css", KIT)))).toBe(0);
  expect(paths.slice(-3)).toEqual([
    "components/Cover/preview.html",
    "sync.json",
    "design-system.json",
  ]);
  expect(JSON.parse(text(parts, "sync.json"))).toEqual({
    hash: hash(parts),
    generator: "pnpm --dir ui run artifact",
    files: paths.toSorted(),
  });
  expect(hash(parts)).toMatch(/^[0-9a-f]{16}$/u);
  expect(JSON.parse(text(parts, "design-system.json"))).toMatchObject({
    v: 3,
    createdOnFiles: { v: 1, at: CHANGE.at },
    editing: "code",
    title: "kinegraph",
    namespace: "kinegraph",
    libraries: [],
    groups: [],
    assetGroups: {},
    docs: { readme: "project/README.md", sections: [] },
    lastChange: { by: "Claude", at: CHANGE.at, via: "Claude Code" },
  });
});

/**
 * A build keeps what the live index holds of the page, and when the system was first made.
 *
 * Scenario: the artifact is built with a live index that holds its first build's time, a section
 * and a blob of the page's, a section of its docs, a group and a group of assets.
 *
 * Expected behavior:
 * - those six are kept as the live index holds them;
 * - the title, the editing and the last change are this build's.
 */
test("a build keeps the live index's own fields", () => {
  const live = {
    createdOnFiles: { v: 1, at: "2026-12-01T09:00:00Z" },
    title: "an older title",
    editing: "page",
    sections: { colour: { order: 1 } },
    blobs: { cover: "blob-1" },
    docs: { readme: "project/README.md", sections: ["project/foundations/colour.md"] },
    groups: [{ id: "parts", title: "Parts" }],
    assetGroups: { marks: { title: "Marks" } },
  };

  const index: unknown = JSON.parse(
    text(artifact(artifactSources(ROOT), { ...CHANGE, live }), "design-system.json"),
  );

  expect(index).toMatchObject({
    createdOnFiles: live.createdOnFiles,
    sections: live.sections,
    blobs: live.blobs,
    docs: { readme: "project/README.md", sections: live.docs.sections },
    groups: live.groups,
    assetGroups: live.assetGroups,
    title: "kinegraph",
    editing: "code",
    lastChange: { at: CHANGE.at, by: "Claude", via: "Claude Code" },
  });
});

/**
 * A leaf is shown without its front matter, and a link into the repository as its text.
 *
 * Scenario: a leaf that covers a file, and links to another leaf and to a page on the web, is shown;
 * then one whose title follows its front matter with no blank line, and whose line holds links of
 * one letter into the repository, one of them of no target and one that opens with `:`, and a link
 * of a scheme of one letter.
 *
 * Expected behavior:
 * - the front matter is gone, and the leaf opens with its title;
 * - each link into the repository is its text alone, and the links of a scheme stay.
 */
test("a leaf is shown without its front matter, and a link into the repository as its text", () => {
  const leaf = [
    "---",
    "covers:",
    "  - ui/design-system/components/kit.css",
    "---",
    "",
    "# Colour",
    "",
    "Read [`type.md`](type.md), and [WCAG](https://www.w3.org/TR/WCAG22/).",
  ].join("\n");

  expect(shown(leaf)).toBe(
    "# Colour\n\nRead `type.md`, and [WCAG](https://www.w3.org/TR/WCAG22/).",
  );
  expect(shown("---\ncovers: []\n---\n# Type\n[a](a.md) [b]() [c](:c) [d](a:b)")).toBe(
    "# Type\na b c [d](a:b)",
  );
});

/**
 * The readme takes the drawing leaf a level down: each heading gains a `#`, and no other `#` does.
 *
 * Scenario: the artifact is built with a drawing leaf whose heading is followed by a line that
 * names a colour by its hex value.
 *
 * Expected behavior:
 * - the heading is of the second level, and the hex value is as written.
 */
test("the readme takes the drawing leaf a level down", () => {
  const drawing = "---\ncovers: []\n---\n\n# Drawing\n\nInk is `#1d1d1b`.\n";

  const readme = text(artifact({ ...artifactSources(ROOT), drawing }, CHANGE), "README.md");

  expect(readme).toContain("\n\n## Drawing\n\nInk is `#1d1d1b`.\n");
});

/**
 * The hash changes with what the artifact shows, and not with when it is built.
 *
 * Scenario: the artifact is built twice at different times, and once with a leaf changed.
 *
 * Expected behavior:
 * - the two builds of the same sources have one hash, though their indexes differ;
 * - the build with the leaf changed has another.
 */
test("the hash changes with what the artifact shows, and not with when it is built", () => {
  const sources = artifactSources(ROOT);
  const changed = changedLeaf(sources);

  const built = artifact(sources, CHANGE);
  const later = artifact(sources, { ...CHANGE, at: "2026-12-20T09:00:00Z" });

  expect(hash(later)).toBe(hash(built));
  expect(text(later, "design-system.json")).not.toBe(text(built, "design-system.json"));
  expect(hash(artifact(changed, CHANGE))).not.toBe(hash(built));
});

/**
 * The cover names only design tokens that `tokens.css` declares, and classes that it defines.
 *
 * Scenario: the cover's first line, the variables that it reads and the classes that it names are
 * read, against `tokens.css` and the cover's own styles.
 *
 * Expected behavior:
 * - its first line tells the page its height;
 * - it sets no theme, which the page sets;
 * - no variable that it reads is undeclared, and no class that it names is undefined.
 */
test("the cover names only design tokens and classes that are defined", () => {
  const declared = new Set(
    [...readFileSync(new URL("tokens.css", KIT), "utf8").matchAll(/(--[\w-]+)\s*:/gu)].map(
      ([, name]) => name,
    ),
  );
  const styles = COVER.slice(COVER.indexOf("<style>"));
  const defined = new Set([...styles.matchAll(/\.([a-z][\w-]*)/gu)].map(([, name]) => name));

  const read = [...COVER.matchAll(/var\((--[\w-]+)\)/gu)].map(([, name]) => name);
  const named = [...COVER.matchAll(/class="([^"]*)"/gu)].flatMap(([, names = ""]) =>
    names.split(" "),
  );

  expect(COVER.split("\n", 1)).toEqual(["<!-- @dsCard height=288 -->"]);
  expect(COVER).not.toMatch(/data-theme/u);
  expect(read.filter((name) => !declared.has(name))).toEqual([]);
  expect(named.filter((name) => !defined.has(name))).toEqual([]);
});

/**
 * Every fill, stroke and radius of the cover's drawing is a class bound to a design token.
 *
 * Scenario: the cover's drawing is read for fills, strokes and radii written on an element, and its
 * styles for each that is not a design token.
 *
 * Expected behavior:
 * - no element writes a fill, a stroke or a radius;
 * - every fill, stroke and radius of its styles reads a design token, or is none.
 */
test("every fill, stroke and radius of the cover is a class", () => {
  const written = [...COVER.matchAll(/\s(?:fill|stroke|stroke-width|rx|ry)="/gu)].map(
    ([found]) => found,
  );
  const styled = [
    ...COVER.matchAll(/(?:^|[\s;{])(fill|stroke|stroke-width|rx)\s*:\s*([^;}]+)/gu),
  ].map(([, property, value = ""]) => `${property}: ${value.trim()}`);

  expect(written).toEqual([]);
  expect(styled.filter((declaration) => !/: (?:var\(--[\w-]+\)|none)$/u.test(declaration))).toEqual(
    [],
  );
  expect(styled).toHaveLength(12);
});

/** What the program says when it is given words that it does not take. */
const USAGE = "give the folder to write the files in, with `--index <file>` or not; or `--hash`";

/**
 * A small repository's design system, by path: a leaf in each folder of leaves, the canvas's design
 * tokens and stylesheet, and a face with its licence.
 */
const DESIGNED = Object.fromEntries(
  [
    ...["canvases/drawing.md", "foundations/a.md", "components/kit.md", "patterns/a.md"]
      .concat("words/a.md")
      .map((path) => [path, `---\ncovers: []\n---\n\n# ${path}\n`]),
    ["canvas/kit/kinegraph.css", ".k-a { gap: 0; }\n"],
    ["canvas/kit/tokens.json", "{}\n"],
    ["canvas/kit/tokens.css", ":root { --ink: #000000; }\n"],
    ["fonts/A-Regular.ttf", "a face"],
    ["fonts/OFL-A.txt", "its licence"],
  ].map(([path = "", body = ""]) => [`ui/design-system/${path}`, body]),
);

/**
 * The program prints the hashes with `--hash`, writes the files into the folder given, and refuses
 * any other words, writing nothing.
 *
 * Scenario: in a small repository, the program runs with `--hash`; with a folder, given from the
 * repository's root; with a folder and a live index; with no word; with `--hash` and a word after
 * it; and with a folder, a live index and a word after them.
 *
 * Expected behavior:
 * - with `--hash` it exits 0, and prints the hash, then each file's hash and path;
 * - with a folder it exits 0, says how many files it wrote under the folder's `project`, read from
 *   the repository's root, and writes each as the artifact holds it, but the index, which holds
 *   the time of the build; with a live index, the index keeps the first build and dates this one
 *   to the second;
 * - with no word, or a word too many, it exits 1, says what it takes, prints nothing, and writes
 *   nothing.
 */
test("the program prints the hashes, or writes the files, and refuses other words", () => {
  const first = { createdOnFiles: { v: 1, at: "2026-12-01T09:00:00Z" } };
  const root = holding({ ...DESIGNED, "live.json": JSON.stringify(first) });
  taking(root, "artifact.ts");
  const parts = artifact(artifactSources(rooted(root)), CHANGE);

  const ran = [
    run(root, "artifact.ts", "--hash"),
    run(root, "artifact.ts", "a"),
    run(root, "artifact.ts", "b", "--index", "live.json"),
    run(root, "artifact.ts"),
    run(root, "artifact.ts", "--hash", "x"),
    run(root, "artifact.ts", "c", "--index", "live.json", "x"),
  ];

  const project = join(realpathSync(root), "a", "project");
  const index = readFileSync(join(root, "b", "project", "design-system.json"), "utf8");
  expect(ran.map(([status, lines, said]) => [status, lines, said.includes(USAGE)])).toEqual([
    [0, [hash(parts), ...hashes(parts)], false],
    [0, [`${parts.length} files under ${project}`], false],
    [0, [`${parts.length} files under ${join(realpathSync(root), "b", "project")}`], false],
    [1, [], true],
    [1, [], true],
    [1, [], true],
  ]);
  expect(
    parts
      .filter(({ path }) => path !== "design-system.json")
      .filter(({ path, body }) => !readFileSync(join(project, path)).equals(Buffer.from(body)))
      .map(({ path }) => path),
  ).toEqual([]);
  expect(index).toContain('"createdOnFiles": {\n    "v": 1,\n    "at": "2026-12-01T09:00:00Z"');
  expect(index).toMatch(/"lastChange": \{\n {4}"by": "Claude",\n {4}"at": "[\d-]{10}T[\d:]{8}Z"/u);
  expect(existsSync(join(root, "c"))).toBe(false);
});

// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's files: what they hold, how a leaf is shown there, the index that
// keeps the page's own fields, the hash by which a published copy is told stale, and the cover.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import {
  artifact,
  type Change,
  hash,
  type Part,
  shown,
  type Sources,
  TAGLINE,
  TITLE,
} from "../src/artifact.ts";
import { cover } from "../src/cover.ts";
import { artifactSources } from "../src/files.ts";

const ROOT = new URL("../../../", import.meta.url);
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
 *   hash, and the index last, made new, with no group and no group of assets;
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
  expect(JSON.parse(text(parts, "design-system.json"))).toMatchObject({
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
 * Scenario: a leaf that covers a file, and links to another leaf and to a page on the web, is shown.
 *
 * Expected behavior:
 * - the front matter is gone, and the leaf opens with its title;
 * - the link to the leaf is its text alone, and the link to the web stays.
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

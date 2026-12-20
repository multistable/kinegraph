// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's files: what they hold, how a leaf is shown there, the index that
// keeps the page's own fields, the hash by which a published copy is told stale, and the program
// that prints the hashes or writes the files.
import { existsSync, readdirSync, readFileSync, realpathSync } from "node:fs";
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
} from "../src/artifact.ts";
import { artifactSources } from "../src/files.ts";
import { holding, ROOT, rooted, run, taking } from "./helpers/repository.ts";

const KIT = new URL("ui/design-system/canvas/kit/", ROOT);
const CHANGE: Change = { at: "2026-12-19T18:00:00Z" };
/** The two files of the artifact that hold its builds, which it does not show. */
const UNSHOWN = ["sync.json", "design-system.json"];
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
 * - every other leaf of the repository is a section at its path, `canvases/departures.md` among
 *   them, but the kit's, which is a part's guide; no generated page is among them, and no Markdown
 *   file opens with front matter;
 * - the canvas's stylesheet is the generated one, byte for byte, and the faces of `fonts/` come with
 *   their licences, and nothing else of the folder;
 * - it holds the cover; `sync.json`, which lists every file and holds the hash, of 16 hex digits;
 *   and the index, of the page's third form, made new, with no section, group, group of assets,
 *   blob or section of its docs;
 * - each file that the artifact shows has a hash of 16 hex digits, said with its path, in the order
 *   of paths;
 * - the index's title is the name of the canvas's `tokens.json`, and says that Claude made the
 *   change, through Claude Code, and never through CI.
 */
test("the artifact holds its readme, the leaves, the stylesheet, the fonts and the cover", () => {
  const parts = artifact(artifactSources(ROOT), CHANGE);
  const paths = parts.map(({ path }) => path);

  const sheet = Buffer.from(text(parts, "kinegraph.css", "latin1"), "latin1");

  expect(text(parts, "README.md")).toMatch(
    /^# kinegraph\n\nThe design tokens[^\n]*\n\n## Drawing a board\n/u,
  );
  expect(paths.filter((path) => path.endsWith(".md"))).toEqual([
    "README.md",
    ...["colour", "motion", "shape", "type"].map((name) => `foundations/${name}.md`),
    "components/Kit/README.md",
    ...["conditions", "graph", "keys", "state"].map((name) => `patterns/${name}.md`),
    "words/words.md",
    "canvases/departures.md",
  ]);
  expect(paths.filter((path) => path.startsWith("fonts/")).toSorted()).toEqual(
    [
      ...["AzeretMono-Variable", "B612-Bold", "B612-Regular", "SairaCondensed-ExtraBold"].map(
        (name) => `fonts/${name}.ttf`,
      ),
      ...["AzeretMono", "B612", "SairaCondensed"].map((family) => `fonts/OFL-${family}.txt`),
    ].toSorted(),
  );
  expect(
    paths
      .filter((path) => path.endsWith(".md"))
      .filter((path) => text(parts, path).startsWith("---")),
  ).toEqual([]);
  expect(Buffer.compare(sheet, readFileSync(new URL("kinegraph.css", KIT)))).toBe(0);
  expect(
    ["components/Cover/preview.html", ...UNSHOWN].filter((path) => !paths.includes(path)),
  ).toEqual([]);
  expect(JSON.parse(text(parts, "sync.json"))).toEqual({
    hash: hash(parts),
    generator: "pnpm --dir ui run artifact",
    files: paths.toSorted(),
  });
  expect(hash(parts)).toMatch(/^[0-9a-f]{16}$/u);
  expect(hashes(parts).map((line) => line.split(/^[0-9a-f]{16} {2}/u))).toEqual(
    paths
      .filter((path) => !UNSHOWN.includes(path))
      .toSorted()
      .map((path) => ["", path]),
  );
  expect(JSON.parse(text(parts, "tokens.json"))).toMatchObject({ name: "kinegraph" });
  expect(JSON.parse(text(parts, "design-system.json"))).toEqual({
    v: 3,
    layout: "files",
    createdOnFiles: { v: 1, at: CHANGE.at },
    editing: "code",
    title: "kinegraph",
    namespace: "kinegraph",
    libraries: [],
    sections: {},
    groups: [],
    assetGroups: {},
    blobs: {},
    docs: { readme: "project/README.md", sections: [] },
    lastChange: {
      by: "Claude",
      at: CHANGE.at,
      via: "Claude Code",
      note: "Built from ui/design-system/ of kinegraph's repository.",
    },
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
    v: 3,
    layout: "files",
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
 * The readme takes the drawing leaf a level down: each line that opens with `#` gains one, and a
 * `#` within a line stays.
 *
 * Scenario: the artifact is built with a drawing leaf whose heading is followed by a line that
 * names a colour by its hex value.
 *
 * Expected behavior:
 * - the heading is of the second level, and the hex value is as written;
 * - one empty line parts the leaf from how a canvas links the kit, which follows it.
 */
test("the readme takes the drawing leaf a level down", () => {
  const drawing = "---\ncovers: []\n---\n\n# Drawing\n\nInk is `#1d1d1b`.\n";

  const readme = text(artifact({ ...artifactSources(ROOT), drawing }, CHANGE), "README.md");

  expect(readme).toContain("\n\n## Drawing\n\nInk is `#1d1d1b`.\n\n## On a Design canvas\n");
});

/**
 * Pairs of files that differ only in where a path, a body and the next file would run together: a
 * file moved; a path and a body; and a body and the next file.
 */
const APART: [Part[], Part[]][] = [
  [[{ path: "a", body: "x" }], [{ path: "b", body: "x" }]],
  [[{ path: "a", body: "bc" }], [{ path: "ab", body: "c" }]],
  [
    [{ path: "a", body: "xb\u0000y" }],
    [
      { path: "a", body: "x" },
      { path: "b", body: "y" },
    ],
  ],
];

/**
 * The hash changes with what the artifact shows, and not with when it is built.
 *
 * Scenario: the artifact is built twice at different times, and once with a leaf changed; then
 * files are hashed in two orders, at two paths, and where a path and a body, or a body and the
 * next file, would run together.
 *
 * Expected behavior:
 * - the two builds of the same sources have one hash, though their indexes differ;
 * - the build with the leaf changed has another;
 * - the same files in another order have one hash, and a file moved, or a path, a body and the
 *   next file read together in another way, has another.
 */
test("the hash changes with what the artifact shows, and not with when it is built", () => {
  const sources = artifactSources(ROOT);
  const changed = changedLeaf(sources);

  const built = artifact(sources, CHANGE);
  const later = artifact(sources, { ...CHANGE, at: "2026-12-20T09:00:00Z" });

  expect(hash(later)).toBe(hash(built));
  expect(text(later, "design-system.json")).not.toBe(text(built, "design-system.json"));
  expect(hash(artifact(changed, CHANGE))).not.toBe(hash(built));
  expect(hash(built.toReversed())).toBe(hash(built));
  expect(APART.map(([one, other]) => hash(one) === hash(other))).toEqual([false, false, false]);
});

/** Returns the message of the error by which a program refused, from what it said on its error stream. */
function refusal(said: string): string | undefined {
  return /^Error: (?<message>.+)$/mu.exec(said)?.groups?.["message"];
}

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
 * The program prints the hashes with `--hash`, and writes the files into the folder given.
 *
 * Scenario: in a small repository, the program runs with `--hash`; with a folder, given from the
 * repository's root; and with a folder and a live index.
 *
 * Expected behavior:
 * - with `--hash` it exits 0, and prints the hash, then each file's hash and path;
 * - with a folder it exits 0, says how many files it wrote under the folder's `project`, read from
 *   the repository's root, and writes each as the artifact holds it, but the index, which holds
 *   the time of the build; with a live index, the index keeps the first build and dates this one
 *   to the second.
 */
test("the program prints the hashes, or writes the files", () => {
  const first = { v: 3, layout: "files", createdOnFiles: { v: 1, at: "2026-12-01T09:00:00Z" } };
  const root = holding({ ...DESIGNED, "live.json": JSON.stringify(first) });
  taking(root, "artifact.ts");
  const parts = artifact(artifactSources(rooted(root)), CHANGE);

  const ran = [
    run(root, "artifact.ts", "--hash"),
    run(root, "artifact.ts", "a"),
    run(root, "artifact.ts", "b", "--index", "live.json"),
  ];

  const project = join(realpathSync(root), "a", "project");
  const index = readFileSync(join(root, "b", "project", "design-system.json"), "utf8");
  expect(ran.map(([status, lines]) => [status, lines])).toEqual([
    [0, [hash(parts), ...hashes(parts)]],
    [0, [`${parts.length} files under ${project}`]],
    [0, [`${parts.length} files under ${join(realpathSync(root), "b", "project")}`]],
  ]);
  expect(
    parts
      .filter(({ path }) => path !== "design-system.json")
      .filter(({ path, body }) => !readFileSync(join(project, path)).equals(Buffer.from(body)))
      .map(({ path }) => path),
  ).toEqual([]);
  expect(index).toContain('"createdOnFiles": {\n    "v": 1,\n    "at": "2026-12-01T09:00:00Z"');
  expect(index).toMatch(/"lastChange": \{\n {4}"by": "Claude",\n {4}"at": "[\d-]{10}T[\d:]{8}Z"/u);
});

/** Words of none of the program's three forms, each with the folder that it would write in. */
const UNTAKEN: [string[], string][] = [
  [[], ""],
  [["--index"], "--index"],
  [["--index", "f"], "--index"],
  [["--hash", "x"], "--hash"],
  [["--hash", "--index", "f"], "--hash"],
  [["c", "--index"], "c"],
  [["c", "--live", "live.json"], "c"],
  [["c", "--index", "live.json", "x"], "c"],
];

/**
 * The program takes its words in three forms alone, `--hash`, `<folder>` and
 * `<folder> --index <file>`, and refuses any others, writing nothing.
 *
 * Scenario: in a small repository that holds a file `live.json`, the program runs with no word;
 * with `--index`, alone or with a file; with `--hash` and a word after it, or `--index` and a
 * file; with a folder and `--index` alone; with a folder, an option of another name and the file;
 * and with a folder, `--index`, the file and a word after them.
 *
 * Expected behavior:
 * - each exits 1, says what it takes, and prints nothing;
 * - none writes a `project/` under its first word, or under the root where it has none.
 */
test("the program refuses words of none of its three forms, and writes nothing", () => {
  const root = holding({ ...DESIGNED, "live.json": "{}" });
  taking(root, "artifact.ts");

  const ran = UNTAKEN.map(([words]) => run(root, "artifact.ts", ...words));

  expect(ran.map(([status, lines, said]) => [status, lines, said.includes(USAGE)])).toEqual(
    UNTAKEN.map(() => [1, [], true]),
  );
  expect(UNTAKEN.filter(([, folder]) => existsSync(join(root, folder, "project")))).toEqual([]);
});

/**
 * The program refuses a file given as the live index that holds no index, and a folder that holds
 * an earlier build, and writes nothing.
 *
 * Scenario: in a small repository that holds an earlier build's `sync.json` in `out/project/`, the
 * program runs with a folder and, as the live index, that `sync.json`; then a file that holds a
 * list; then one that holds a text; then with `out` as the folder.
 *
 * Expected behavior:
 * - each of the first three exits 1, prints nothing, names the file, says what it holds, and asks
 *   for the live `project/design-system.json`, and none writes its folder;
 * - the last exits 1, prints nothing, names `out/project/`, says why and what to give, and
 *   `out/project/` holds its `sync.json` alone, as before.
 */
test("the program refuses a file that is no index, or a used folder, and writes nothing", () => {
  const sync = { hash: "0123456789abcdef", generator: "pnpm --dir ui run artifact", files: [] };
  const root = holding({
    ...DESIGNED,
    "out/project/sync.json": JSON.stringify(sync),
    "list.json": "[1]",
    "text.json": '"x"',
  });
  taking(root, "artifact.ts");
  const at = (path: string): string => join(realpathSync(root), path);

  const ran = [
    run(root, "artifact.ts", "d", "--index", "out/project/sync.json"),
    run(root, "artifact.ts", "e", "--index", "list.json"),
    run(root, "artifact.ts", "f", "--index", "text.json"),
    run(root, "artifact.ts", "out"),
  ];

  expect(ran.map(([status, lines, said]) => [status, lines, refusal(said)])).toEqual([
    [
      1,
      [],
      `${at("out/project/sync.json")} holds no index of the artifact, but an object whose \`v\` is missing and whose \`layout\` is missing: give the live \`project/design-system.json\``,
    ],
    [
      1,
      [],
      `${at("list.json")} holds no index of the artifact, but a list: give the live \`project/design-system.json\``,
    ],
    [
      1,
      [],
      `${at("text.json")} holds no index of the artifact, but the value "x": give the live \`project/design-system.json\``,
    ],
    [
      1,
      [],
      `${at("out/project")} exists, and a file of an earlier build would stand beside the new ones: give a folder that holds no \`project/\`, or remove it`,
    ],
  ]);
  expect(["d", "e", "f"].filter((folder) => existsSync(join(root, folder)))).toEqual([]);
  expect(readdirSync(join(root, "out/project"))).toEqual(["sync.json"]);
});

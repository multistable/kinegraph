// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's files: what they hold, the readme that takes the drawing leaf, the
// artifact's index, which keeps its page's own fields, the hash by which a published copy is told
// stale, and the program that prints the hashes or writes the files.
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { basename, join } from "node:path";

import { expect, test } from "vitest";

import {
  artifact,
  type Change,
  hash,
  hashes,
  type ArtifactFile,
  type ArtifactSources,
} from "../src/artifact.ts";
import { artifactSources, DESIGN, GENERATED } from "../src/files.ts";
import { holding, ROOT, rooted, run, taking } from "./helpers/repository.ts";

/** The generated files of `canvas/kit/`, by their paths from the root. */
const KIT = Object.values(GENERATED).filter((path) => path.startsWith(`${DESIGN}/canvas/kit/`));
const CHANGE: Change = { at: "2026-12-19T18:00:00Z" };
/** The two files of the artifact that hold its builds, which it does not show. */
const UNSHOWN = ["sync.json", "design-system.json"];
/** Returns the bytes of a file of the artifact, or none where it has no such file. */
function bytes(files: readonly ArtifactFile[], path: string): Buffer {
  return Buffer.from(files.find((file) => file.path === path)?.body ?? "");
}

/** Returns the text of a file of the artifact, or an empty text where it has none. */
function text(files: readonly ArtifactFile[], path: string): string {
  return bytes(files, path).toString("utf8");
}

/** Returns the sources with the first leaf's text changed by one character. */
function changedLeaf(sources: ArtifactSources): ArtifactSources {
  const [first, ...others] = sources.leaves;
  return {
    ...sources,
    leaves: [{ path: first?.path ?? "", text: `${first?.text ?? ""}.` }, ...others],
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
 * - every other leaf of the repository stands at its path, `canvases/departures.md` among them,
 *   but the kit's at `components/Kit/README.md`; no generated page is among them, and no Markdown
 *   file opens with front matter;
 * - each generated file of `canvas/kit/`, the canvas's design tokens and stylesheet, is the
 *   repository's, byte for byte, and the faces of `fonts/` come with their licences, and nothing
 *   else of the folder;
 * - it holds the cover; `sync.json`, which lists every file and holds the hash, of 16 hex digits;
 *   and the artifact's index, of the third form, made new, with no section, group, group of
 *   assets, blob or section of its docs;
 * - each file that the artifact shows has a hash of 16 hex digits, said with its path, in the order
 *   of paths;
 * - the title in the artifact's index is the name of the canvas's `tokens.json`, and the index
 *   says that Claude made the change, through Claude Code, and never through CI.
 */
test("the artifact holds its readme, the leaves, the canvas's files, the fonts and the cover", () => {
  const files = artifact(artifactSources(ROOT), CHANGE);
  const paths = files.map(({ path }) => path);

  expect(text(files, "README.md")).toMatch(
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
      .filter((path) => text(files, path).startsWith("---")),
  ).toEqual([]);
  expect(
    KIT.filter((path) => !bytes(files, basename(path)).equals(readFileSync(new URL(path, ROOT)))),
  ).toEqual([]);
  expect(
    ["components/Cover/preview.html", ...UNSHOWN].filter((path) => !paths.includes(path)),
  ).toEqual([]);
  expect(JSON.parse(text(files, "sync.json"))).toEqual({
    hash: hash(files),
    generator: "pnpm --dir ui run artifact",
    files: paths.toSorted(),
  });
  expect(hash(files)).toMatch(/^[0-9a-f]{16}$/u);
  expect(hashes(files).map((line) => line.split(/^[0-9a-f]{16} {2}/u))).toEqual(
    paths
      .filter((path) => !UNSHOWN.includes(path))
      .toSorted()
      .map((path) => ["", path]),
  );
  expect(JSON.parse(text(files, "tokens.json"))).toMatchObject({ name: "kinegraph" });
  expect(JSON.parse(text(files, "design-system.json"))).toEqual({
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
 * A build keeps what the live index holds of the artifact's page, and when the system was first
 * made.
 *
 * Scenario: the artifact is built with a live index that holds its first build's time, a section
 * and a blob of the artifact's page, a section of its docs, a group and a group of assets.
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
 * The readme takes the drawing leaf a level down, where each line that opens with `#` gains one
 * and a `#` within a line stays, then says where a canvas finds the system's files.
 *
 * Scenario: the artifact is built with a drawing leaf whose heading follows its front matter with
 * no empty line, and is followed by a line that names a colour by its hex value, then by a heading
 * a level deeper and a line under it.
 *
 * Expected behavior:
 * - the front matter is gone; the first heading is of the second level, the deeper one of the
 *   third, and the hex value is as written;
 * - one empty line parts the leaf from what follows it: where a canvas finds the system's files,
 *   `ds/kinegraph/`, so that the link of DS-BOARD-001 finds `ds/kinegraph/kinegraph.css`.
 */
test("the readme takes the drawing leaf a level down, then says where a canvas finds the files", () => {
  const drawing =
    "---\ncovers: []\n---\n# Drawing\n\nInk is `#1d1d1b`.\n\n## Lines\n\nOne weight.\n";

  const readme = text(artifact({ ...artifactSources(ROOT), drawing }, CHANGE), "README.md");

  expect(readme).toContain(
    [
      "\n\n## Drawing\n\nInk is `#1d1d1b`.\n\n### Lines\n\nOne weight.\n\n## On a Design canvas\n\n",
      "A canvas that picks this system finds its files under `ds/kinegraph/`, so that the link of ",
      "DS-BOARD-001 above finds `ds/kinegraph/kinegraph.css`.\n",
    ].join(""),
  );
});

/**
 * Pairs of files that differ only in where a path, a body and the next file would run together: a
 * file moved; a path and a body; and a body and the next file.
 */
const APART: [ArtifactFile[], ArtifactFile[]][] = [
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
 * - the two builds of the same sources have one hash, though the artifact's index of each differs;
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

/** Returns the message of the error by which a program refused, from its error stream. */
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

/** Returns a small repository that holds the design system and the files given, with the program. */
function programmed(files: Readonly<Record<string, string>>): string {
  const root = holding({ ...DESIGNED, ...files });
  taking(root, "artifact.ts");
  return root;
}

/**
 * The program prints the hashes with `--hash`.
 *
 * Scenario: in a small repository, the program runs with `--hash`.
 *
 * Expected behavior:
 * - it exits 0, and prints the hash, then each file's hash and path.
 */
test("the program prints the hashes", () => {
  const root = programmed({});
  const files = artifact(artifactSources(rooted(root)), CHANGE);

  const [status, lines] = run(root, "artifact.ts", "--hash");

  expect([status, lines]).toEqual([0, [hash(files), ...hashes(files)]]);
});

/**
 * The program writes the files into the folder given.
 *
 * Scenario: in a small repository, the program runs with a folder, given from the repository's
 * root, which exists and holds a file but no `project/`.
 *
 * Expected behavior:
 * - it exits 0, and says how many files it wrote under the folder's `project`, read from the
 *   repository's root;
 * - it writes each as the artifact holds it, but the artifact's index, which holds the time of the
 *   build.
 */
test("the program writes the files into the folder given", () => {
  const root = programmed({ "a/notes.md": "kept" });
  const files = artifact(artifactSources(rooted(root)), CHANGE);

  const [status, lines] = run(root, "artifact.ts", "a");

  const project = join(realpathSync(root), "a", "project");
  expect([status, lines]).toEqual([0, [`${files.length} files under ${project}`]]);
  expect(
    files
      .filter(({ path }) => path !== "design-system.json")
      .filter(({ path, body }) => !readFileSync(join(project, path)).equals(Buffer.from(body)))
      .map(({ path }) => path),
  ).toEqual([]);
});

/**
 * With a live index, the artifact's index that the program writes keeps the first build, and dates
 * this one.
 *
 * Scenario: in a small repository that holds a live index of a first build, the program runs with
 * a folder and that index.
 *
 * Expected behavior:
 * - it exits 0, and says how many files it wrote under the folder's `project`, read from the
 *   repository's root;
 * - the artifact's index keeps the first build, and dates this one to the second.
 */
test("with a live index, the program keeps the first build and dates this one", () => {
  const first = { v: 3, layout: "files", createdOnFiles: { v: 1, at: "2026-12-01T09:00:00Z" } };
  const root = programmed({ "live.json": JSON.stringify(first) });
  const files = artifact(artifactSources(rooted(root)), CHANGE);

  const [status, lines] = run(root, "artifact.ts", "b", "--index", "live.json");

  const project = join(realpathSync(root), "b", "project");
  const index = readFileSync(join(project, "design-system.json"), "utf8");
  expect([status, lines]).toEqual([0, [`${files.length} files under ${project}`]]);
  expect(index).toContain('"createdOnFiles": {\n    "v": 1,\n    "at": "2026-12-01T09:00:00Z"');
  expect(index).toMatch(/"lastChange": \{\n {4}"by": "Claude",\n {4}"at": "[\d-]{10}T[\d:]{8}Z"/u);
});

/** Words of none of the program's three forms, each with the folder that it would write in. */
const UNTAKEN: [string[], string][] = [
  [[], ""],
  [[""], ""],
  [["-h"], "-h"],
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
 * Scenario: in a small repository that holds a file `live.json`, the program runs once with the
 * words of a case of `UNTAKEN`: no word; an empty word, or `-h`, as the first; `--index`, alone or
 * with a file; `--hash` and a word after it, or `--index` and a file; a folder and `--index` alone;
 * a folder, an option of another name and the file; or a folder, `--index`, the file and a word
 * after them.
 *
 * Expected behavior:
 * - it exits 1, says what it takes, and prints nothing;
 * - it writes no `project/` under its first word, or under the root where that word is empty or
 *   there is none.
 */
test.each(UNTAKEN)(
  "the program refuses words of none of its three forms, and writes nothing: %j",
  (words, folder) => {
    const root = programmed({ "live.json": "{}" });

    const [status, lines, said] = run(root, "artifact.ts", ...words);

    expect([status, lines, said.includes(USAGE)]).toEqual([1, [], true]);
    expect(existsSync(join(root, folder, "project"))).toBe(false);
  },
);

/** An earlier build's `sync.json`. */
const SYNC = JSON.stringify({
  hash: "0123456789abcdef",
  generator: "pnpm --dir ui run artifact",
  files: [],
});

/**
 * Files that hold no index, by path, each given to the program as the live index: what each holds,
 * and how the program says it: an earlier build's `sync.json`, a list, a text, an index of another
 * `v`, and one of no `layout`.
 */
const NO_INDEX: [string, string, string][] = [
  ["out/project/sync.json", SYNC, "an object whose `v` is missing and whose `layout` is missing"],
  ["list.json", "[1]", "a list"],
  ["text.json", '"x"', 'the value "x"'],
  [
    "old.json",
    '{ "v": 2, "layout": "files" }',
    'an object whose `v` is 2 and whose `layout` is "files"',
  ],
  ["bare.json", '{ "v": 3 }', "an object whose `v` is 3 and whose `layout` is missing"],
];

/**
 * The program refuses a file given as the live index that holds no index, and writes nothing.
 *
 * Scenario: in a small repository that holds a file of `NO_INDEX`, the program runs with a folder
 * of its own and that file as the live index.
 *
 * Expected behavior:
 * - it exits 1, prints nothing, names the file, says what it holds, and asks for the live
 *   `project/design-system.json`;
 * - it does not write its folder.
 */
test.each(NO_INDEX)(
  "the program refuses a file that is no index, and writes nothing: %s",
  (path, body, holds) => {
    const root = programmed({ [path]: body });

    const [status, lines, said] = run(root, "artifact.ts", "f", "--index", path);

    expect([status, lines, refusal(said)]).toEqual([
      1,
      [],
      `${join(realpathSync(root), path)} holds no index of the artifact, but ${holds}: give the live \`project/design-system.json\``,
    ]);
    expect(existsSync(join(root, "f"))).toBe(false);
  },
);

/** Folders whose `project/` exists, each with what it holds: an earlier build's `sync.json`, or none. */
const USED: [string, string[]][] = [
  ["out", ["sync.json"]],
  ["empty", []],
];

/**
 * The program refuses a folder whose `project/` exists, and writes nothing.
 *
 * Scenario: in a small repository where the folder of a case of `USED` holds a `project/` with the
 * files of the case, the program runs with that folder.
 *
 * Expected behavior:
 * - it exits 1, prints nothing, names the folder's `project`, says why and what to give;
 * - the folder's `project/` holds what it held, as before: `out/project/` its `sync.json` alone,
 *   and `empty/project/` nothing.
 */
test.each(USED)("the program refuses a used folder, and writes nothing: %s", (folder, held) => {
  const root = programmed(
    Object.fromEntries(held.map((name) => [`${folder}/project/${name}`, SYNC])),
  );
  mkdirSync(join(root, folder, "project"), { recursive: true });

  const [status, lines, said] = run(root, "artifact.ts", folder);

  expect([status, lines, refusal(said)]).toEqual([
    1,
    [],
    `${join(realpathSync(root), folder, "project")} exists, and this program writes only into a \`project/\` that it makes, so that no file of an earlier build stands beside the new ones: give a folder that holds no \`project/\`, or remove it`,
  ]);
  expect(readdirSync(join(root, folder, "project"))).toEqual(held);
});

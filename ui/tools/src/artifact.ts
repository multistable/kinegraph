// SPDX-License-Identifier: Apache-2.0
// The design system as the files of a claude.ai Design System artifact, built from the repository
// so that a board drawn on claude.ai is drawn to the same design rules and kit as one in git.
//
// The files stand under `project/`: `README.md`, the system's one line, then the drawing leaf and
// where a canvas finds the system's files; the canvas's design tokens and stylesheet,
// `tokens.json`, `tokens.css` and `kinegraph.css`; the faces with their licences; each other leaf
// at its path, but the kit's at `components/Kit/README.md`; the cover,
// `components/Cover/preview.html`; `sync.json`, the hash of all of these and the list of every
// file; and `design-system.json`, the artifact's index, with `editing: code`, so that the
// artifact's page is read-only and the next build replaces it. What that page keeps in the index,
// and when the system was first made, are taken from the live index where one is given. Nothing
// here is committed, and nothing in CI publishes.
import { createHash } from "node:crypto";
import { dirname } from "node:path/posix";

import { SHEET } from "./boards.ts";
import { cover } from "./cover.ts";
import { record } from "./json.ts";

/** The artifact's title, by which a Design canvas on claude.ai picks the system: `tokens.json`'s name. */
export const TITLE = "kinegraph";

/** What the system is, in one line: the readme's first, and the cover's. */
export const TAGLINE =
  "The design tokens, the kit and the design rules of kinegraph's web page, for the boards of a canvas.";

/** The name of the folder under `ds/` in which a canvas installs the system's files. */
export const NAMESPACE = "kinegraph";

/** The command that builds the artifact's files. */
export const BUILDER = "pnpm --dir ui run artifact";

/**
 * Who the artifact's index says made the last change, and through what. A `via` that opens with
 * "CI" is shown on the artifact's page as a copy that the next run may overwrite, which this is
 * not.
 */
const CHANGED = { by: "Claude", via: "Claude Code" } as const;

/** The two files that the hash leaves out: the one that holds it, and the artifact's index. */
const UNHASHED = new Set(["sync.json", "design-system.json"]);

/** A file of the artifact: its path under `project/`, and its text or its bytes. */
export interface ArtifactFile {
  readonly path: string;
  readonly body: string | Uint8Array;
}

/** What the artifact is built from: the drawing leaf, the other leaves, and the files copied whole. */
export interface ArtifactSources {
  /** The text of `canvases/drawing.md`. */
  readonly drawing: string;
  /** Each other leaf, by its path in `ui/design-system/`, and its text. */
  readonly leaves: readonly { readonly path: string; readonly text: string }[];
  /**
   * The canvas's design tokens and stylesheet, and the faces of `fonts/` with their licences, by
   * their paths in the artifact.
   */
  readonly copied: readonly ArtifactFile[];
}

/** The live index: the artifact's index as its page holds it, an object of named fields. */
export type LiveIndex = Readonly<Record<string, unknown>>;

/** When the artifact was built, and the live index that it replaces, where there is one. */
export interface Change {
  readonly at: string;
  readonly live?: LiveIndex | undefined;
}

/** The form of the artifact's index that this builder writes, and takes as a live index. */
const FORM = { v: 3, layout: "files" } as const;

/**
 * Returns a value read from JSON as the live index, or nothing where it is no index of the form
 * that this builder writes: an object whose `v` is 3 and whose `layout` is `"files"`.
 */
export function liveIndex(value: unknown): LiveIndex | undefined {
  const fields = record(value);
  return fields?.v === FORM.v && fields.layout === FORM.layout ? fields : undefined;
}

/**
 * Where a canvas that picks the system finds its files, after the drawing leaf, so that the link of
 * DS-BOARD-001 finds the sheet: the folder of the path that the check `boards` holds a link to.
 */
const ON_A_CANVAS = `
## On a Design canvas

A canvas that picks this system finds its files under \`${dirname(SHEET)}/\`, so that the link of DS-BOARD-001 above finds \`${SHEET}\`.
`;

/** Returns a leaf as the artifact shows it: without its front matter. */
function shown(markdown: string): string {
  return markdown.replace(/^---\n[\s\S]*?\n---\n+/u, "");
}

/**
 * Returns where a leaf stands in the artifact: at its path, but the kit's at
 * `components/Kit/README.md`.
 */
function placed(path: string): string {
  return path === "components/kit.md" ? "components/Kit/README.md" : path;
}

/**
 * Returns what the artifact shows, every file but the two that hold builds, in the order of paths
 * by their code units, as `sync.json` lists them, which no machine's language changes.
 */
function shownInOrder(files: readonly ArtifactFile[]): ArtifactFile[] {
  return files
    .filter(({ path }) => !UNHASHED.has(path))
    .toSorted((one, other) => Number(one.path > other.path) - Number(one.path < other.path));
}

/** Returns the hash of what the artifact shows: each file's path and body, in the order of paths. */
export function hash(files: readonly ArtifactFile[]): string {
  const digest = createHash("sha256");
  for (const { path, body } of shownInOrder(files)) {
    digest.update(`${path}\0`);
    digest.update(body);
    digest.update("\0");
  }
  return digest.digest("hex").slice(0, 16);
}

/** Returns the hash of each file that the artifact shows, by its path, so that a stale one is seen. */
export function hashes(files: readonly ArtifactFile[]): string[] {
  return shownInOrder(files).map(
    ({ path, body }) => `${createHash("sha256").update(body).digest("hex").slice(0, 16)}  ${path}`,
  );
}

/**
 * Returns the artifact's index, which says that code alone edits the artifact's page, and that no
 * preview loads a library. When the system was first made, and that page's own fields, its sections,
 * groups, groups of assets, blobs and the sections of its docs, which a first build makes empty
 * since the system has no asset, are kept from the live index.
 */
function index({ at, live: kept }: Change): string {
  const written = {
    v: FORM.v,
    layout: FORM.layout,
    createdOnFiles: kept?.createdOnFiles ?? { v: 1, at },
    editing: "code",
    title: TITLE,
    namespace: NAMESPACE,
    libraries: [],
    sections: kept?.sections ?? {},
    groups: kept?.groups ?? [],
    assetGroups: kept?.assetGroups ?? {},
    blobs: kept?.blobs ?? {},
    docs: { readme: "project/README.md", sections: record(kept?.docs)?.sections ?? [] },
    lastChange: {
      by: CHANGED.by,
      at,
      via: CHANGED.via,
      note: "Built from ui/design-system/ of kinegraph's repository.",
    },
  };
  return `${JSON.stringify(written, null, 2)}\n`;
}

/** Returns the readme: the system's name and its one line, then the drawing leaf a level down. */
function readme(drawing: string): string {
  const leaf = shown(drawing).replaceAll(/^#/gmu, "##").trimEnd();
  return `# ${TITLE}\n\n${TAGLINE}\n\n${leaf}\n${ON_A_CANVAS}`;
}

/** Returns every file of the artifact. */
export function artifact(sources: ArtifactSources, change: Change): ArtifactFile[] {
  const shownFiles: ArtifactFile[] = [
    { path: "README.md", body: readme(sources.drawing) },
    ...sources.copied,
    ...sources.leaves.map(({ path, text }) => ({ path: placed(path), body: shown(text) })),
    { path: "components/Cover/preview.html", body: cover(TITLE, TAGLINE) },
  ];
  const files = [...shownFiles.map(({ path }) => path), ...UNHASHED].toSorted();
  const sync = { hash: hash(shownFiles), generator: BUILDER, files };
  return [
    ...shownFiles,
    { path: "sync.json", body: `${JSON.stringify(sync, null, 2)}\n` },
    { path: "design-system.json", body: index(change) },
  ];
}

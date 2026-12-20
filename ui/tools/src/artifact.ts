// SPDX-License-Identifier: Apache-2.0
// The design system as the files of a claude.ai Design System artifact, built from the repository
// so that a board drawn on claude.ai is drawn to the same design rules and kit as one in git.
//
// The files stand under `project/`: `README.md`, the system's one line, then the drawing leaf and how
// a canvas links the kit; the canvas's design tokens and stylesheet, `tokens.json`, `tokens.css` and
// `kinegraph.css`; the faces with their licences; every other leaf as a section at its path, but the
// kit's leaf as `components/Kit/README.md`; the cover, `components/Cover/preview.html`, after them;
// `sync.json`, the hash of all of these and the list of every file; and `design-system.json`, the
// artifact's index, with `editing: code`, so that its page is read-only and the next build replaces
// it. What the page keeps in the index, and when the system was first made, are taken from the live
// index where one is given. Nothing here is committed, and nothing in CI publishes.
import { createHash } from "node:crypto";

import { cover } from "./cover.ts";
import { record } from "./json.ts";

/** The artifact's title, by which a Design canvas on claude.ai picks the system: `tokens.json`'s name. */
export const TITLE = "kinegraph";

/** What the system is, in one line: the readme's first, and the cover's. */
export const TAGLINE =
  "The design tokens, the kit and the design rules of kinegraph's web page, for the boards of a canvas.";

/** The name under which a canvas installs the system's files: `ds/kinegraph/`. */
export const NAMESPACE = "kinegraph";

/** The command that builds the artifact's files. */
export const BUILDER = "pnpm --dir ui run artifact";

/**
 * Who the index says made the last change, and through what. A `via` that opens with "CI" is shown
 * on the page as a copy that the next run may overwrite, which this is not.
 */
const CHANGED = { by: "Claude", via: "Claude Code" } as const;

/** The two files that the hash leaves out: the one that holds it, and the index, which holds a time. */
const UNHASHED = new Set(["sync.json", "design-system.json"]);

/** A file of the artifact: its path under `project/`, and its text or its bytes. */
export interface Part {
  readonly path: string;
  readonly body: string | Uint8Array;
}

/** What the artifact is built from: the drawing leaf, the other leaves, and the files copied whole. */
export interface Sources {
  /** The text of `canvases/drawing.md`. */
  readonly drawing: string;
  /** Each other leaf, by its path in `ui/design-system/`. */
  readonly leaves: readonly Part[];
  /**
   * The canvas's design tokens and stylesheet, and the faces of `fonts/` with their licences, by
   * their paths in the artifact.
   */
  readonly copied: readonly Part[];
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

/** How a canvas links the system, after the drawing leaf. */
const ON_A_CANVAS = `
## On a Design canvas

A canvas that picks this system installs its files at \`ds/${NAMESPACE}/\`. A board links \`kinegraph.css\` as DS-BOARD-001 says: \`<link rel="stylesheet" href="ds/${NAMESPACE}/kinegraph.css">\`. The sheet stands alone: the design tokens of both themes, the faces inline with their licences, the type styles and the kit's parts, the classes \`k-\`. A board's root is \`<div class="k-board" data-theme="light">\`, or \`"dark"\`.
`;

/**
 * Returns a leaf as the artifact shows it: without its front matter, and with each link into the
 * repository written as its text, since it leads nowhere there.
 */
export function shown(markdown: string): string {
  return markdown
    .replace(/^---\n[\s\S]*?\n---\n+/u, "")
    .replaceAll(/\[([^\]]+)\]\((?![a-z]+:)[^)]*\)/gu, "$1");
}

/** Returns where a leaf stands in the artifact: a section by its path, the kit's as a part's guide. */
function placed(path: string): string {
  return path === "components/kit.md" ? "components/Kit/README.md" : path;
}

/**
 * Returns what the artifact shows, every file but the two that hold builds, in the order of paths
 * by their code units, as `sync.json` lists them, which no machine's language changes.
 */
function shownInOrder(parts: readonly Part[]): Part[] {
  return parts
    .filter(({ path }) => !UNHASHED.has(path))
    .toSorted((one, other) => Number(one.path > other.path) - Number(one.path < other.path));
}

/** Returns the hash of what the artifact shows: each file's path and body, in the order of paths. */
export function hash(parts: readonly Part[]): string {
  const digest = createHash("sha256");
  for (const { path, body } of shownInOrder(parts)) {
    digest.update(`${path}\0`);
    digest.update(body);
    digest.update("\0");
  }
  return digest.digest("hex").slice(0, 16);
}

/** Returns the hash of each file that the artifact shows, by its path, so that a stale one is seen. */
export function hashes(parts: readonly Part[]): string[] {
  return shownInOrder(parts).map(
    ({ path, body }) => `${createHash("sha256").update(body).digest("hex").slice(0, 16)}  ${path}`,
  );
}

/**
 * Returns the artifact's index: a page that code alone edits, with no preview that loads a library.
 * When the system was first made, the page's own sections, blobs and docs' sections, and its groups
 * and groups of assets, which a first build makes empty since the system has no asset, are kept
 * from the live index.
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

/** Returns every file of the artifact: the cover after what it shows, then `sync.json` and the index. */
export function artifact(sources: Sources, change: Change): Part[] {
  const shownParts: Part[] = [
    { path: "README.md", body: readme(sources.drawing) },
    ...sources.copied,
    ...sources.leaves.map(({ path, body }) => ({
      path: placed(path),
      body: typeof body === "string" ? shown(body) : body,
    })),
    { path: "components/Cover/preview.html", body: cover(TITLE, TAGLINE) },
  ];
  const files = [...shownParts.map(({ path }) => path), ...UNHASHED].toSorted();
  const sync = { hash: hash(shownParts), generator: BUILDER, files };
  return [
    ...shownParts,
    { path: "sync.json", body: `${JSON.stringify(sync, null, 2)}\n` },
    { path: "design-system.json", body: index(change) },
  ];
}

// SPDX-License-Identifier: Apache-2.0
// The design system's generated files, written from its sources as the repository holds them.
//
// Every path here is named from the repository's root. The sources are `foundations/tokens.json`,
// `foundations/contrast.json`, `components/kit.css`, the fonts with their licences, and the leaves;
// the generated files are the canvas's design tokens and stylesheet, three pages, and the page's
// stylesheet and list of the kit's parts. A page, the page's stylesheet and the list are laid out
// by Prettier, as the check `layout` lays out every other file. A source that does not exist
// is a reason that nothing is written: the table, the contrast pairs, the kit and the folders of the
// leaves are looked for before the table is read, and the fonts and their licences once it is
// taken; so is each reason that the contrast pairs are refused, read once the fonts are there, and
// then a kit that a parser cannot read, at its line.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, isAbsolute, normalize } from "node:path/posix";

import { format, resolveConfig } from "prettier";

import type { ArtifactSources } from "./artifact.ts";
import { system, type System } from "./boards.ts";
import { pairs } from "./contrast.ts";
import { leaf, LEAF_FOLDERS, type Leaf, type Repository } from "./leaves.ts";
import { classesPage, kitHeadings, partsList, rulesPage, tokensPage } from "./pages.ts";
import { kinegraphCss, licenceFile, pageCss, tokensCss, tokensJson } from "./sheet.ts";
import { read } from "./table.ts";

/** The design system's folder. */
export const DESIGN = "ui/design-system";

/** The command that writes the generated files again. */
export const COMMAND = "pnpm --dir ui run gen";

/** Each generated file. */
export const GENERATED = {
  tokensJson: `${DESIGN}/canvas/kit/tokens.json`,
  tokensCss: `${DESIGN}/canvas/kit/tokens.css`,
  sheet: `${DESIGN}/canvas/kit/kinegraph.css`,
  tokensPage: `${DESIGN}/foundations/tokens.md`,
  classesPage: `${DESIGN}/components/parts.md`,
  rulesPage: `${DESIGN}/design-rules.md`,
  pageSheet: `${DESIGN}/page/kinegraph.css`,
  partsList: `${DESIGN}/page/parts.json`,
} as const;

/** A generated file: where it is, and what it holds. */
export interface Written {
  readonly path: string;
  readonly text: string;
}

/** A reason why the generated files cannot be written, the file that holds it, and its line. */
export interface Fault {
  readonly path: string;
  /** The line of the file, where the reason has one. */
  readonly line?: number;
  readonly says: string;
}

/** The generated files, or each reason why they cannot be written. */
export type Outcome =
  | { readonly kind: "written"; readonly files: readonly Written[] }
  | { readonly kind: "refused"; readonly faults: readonly Fault[] };

/** What the boards are drawn with, or each reason why it cannot be read. */
export type Drawn =
  | { readonly kind: "drawn"; readonly system: System }
  | { readonly kind: "refused"; readonly faults: readonly string[] };

/** Returns a file's text, by its path from the root given, or nothing where it does not exist. */
export function textOf(root: URL, path: string): string | undefined {
  const at = new URL(path, root);
  return existsSync(at) ? readFileSync(at, "utf8") : undefined;
}

/** Returns the names in a folder, given with its closing `/`, or none where it is no folder. */
function listing(folder: URL): string[] {
  return existsSync(folder) ? readdirSync(folder) : [];
}

/**
 * Returns the repository whose root is given, as the checks read it. A path exists only below
 * the root, and only as the repository spells it: each of its parts is found in its folder's
 * listing, case and all, so that a laptop's file system, which may ignore case, and CI's agree.
 * A folder's names are its listing, and none where it does not exist so.
 */
export function repository(root: URL): Repository {
  /** Returns where a path is, with its closing `/`, or nothing where it does not exist. */
  const place = (path: string): URL | undefined => {
    const parts = normalize(path)
      .split("/")
      .filter((part) => part !== "");
    let folder = root;
    for (const part of parts) {
      if (!listing(folder).includes(part)) {
        return undefined;
      }
      folder = new URL(`${encodeURIComponent(part)}/`, folder);
    }
    return isAbsolute(path) ? undefined : folder;
  };
  const exists = (path: string): boolean => place(path) !== undefined;
  return {
    exists,
    read: (path) => (exists(path) ? textOf(root, path) : undefined),
    names: (folder) => {
      const found = place(folder);
      return found === undefined ? [] : listing(found);
    },
  };
}

/** Returns the path of each leaf, folder by folder and by name, leaving out the generated pages. */
function leafPaths(root: URL): string[] {
  const generated = new Set<string>(Object.values(GENERATED));
  return LEAF_FOLDERS.flatMap((folder) =>
    readdirSync(new URL(`${DESIGN}/${folder}/`, root))
      .filter((name) => name.endsWith(".md"))
      .toSorted()
      .map((name) => `${DESIGN}/${folder}/${name}`)
      .filter((path) => !generated.has(path)),
  );
}

/** Returns the leaves, folder by folder and by name, leaving out the generated pages. */
export function leaves(root: URL): Leaf[] {
  return leafPaths(root).map((path) => leaf(path, readFileSync(new URL(path, root), "utf8")));
}

/**
 * Returns every board of every canvas, by its path, as the repository holds it. Each name is
 * escaped in the file's address, so that a `%`, `#` or `?` in it is read as a letter.
 */
export function boards(root: URL): Written[] {
  const canvases = new URL(`${DESIGN}/canvases/`, root);
  return readdirSync(canvases, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap(({ name }) => {
      const canvas = new URL(`${encodeURIComponent(name)}/`, canvases);
      return readdirSync(canvas)
        .filter((file) => file.endsWith(".dc.html"))
        .toSorted()
        .map((file) => ({
          path: `${DESIGN}/canvases/${name}/${file}`,
          text: readFileSync(new URL(encodeURIComponent(file), canvas), "utf8"),
        }));
    });
}

/**
 * Returns what the boards are drawn with, or each reason why it cannot be read: the table or the
 * canvas's stylesheet that does not exist, else each reason that the table is refused.
 */
export function drawnWith(root: URL): Drawn {
  const absent = [TABLE_FILE, GENERATED.sheet].filter((path) => !existsSync(new URL(path, root)));
  if (absent.length > 0) {
    return { kind: "refused", faults: absent.map((path) => `\`${path}\` does not exist`) };
  }
  const taken = read(readFileSync(new URL(TABLE_FILE, root), "utf8"));
  if (taken.kind === "refused") {
    return taken;
  }
  const sheet = readFileSync(new URL(GENERATED.sheet, root), "utf8");
  return { kind: "drawn", system: system(sheet, taken.table) };
}

/** The leaf of how a board is drawn, which the Design System artifact takes as its readme. */
const DRAWING = `${DESIGN}/canvases/drawing.md`;

/**
 * Returns what the Design System artifact is built from, as the repository holds it: the drawing
 * leaf; each other leaf, by its path in the design system's folder; and the generated files of
 * `canvas/kit/` by their names, then each face and licence of `fonts/` by its path there.
 */
export function artifactSources(root: URL): ArtifactSources {
  const within = (path: string): string => path.slice(DESIGN.length + 1);
  const kit = Object.values(GENERATED)
    .filter((path) => path.startsWith(`${DESIGN}/canvas/kit/`))
    .map((path) => ({ path: basename(path), body: readFileSync(new URL(path, root)) }));
  const fonts = readdirSync(new URL(`${DESIGN}/fonts/`, root))
    .filter((name) => /\.ttf$|^OFL-/u.test(name))
    .map((name) => `${DESIGN}/fonts/${name}`)
    .map((path) => ({ path: within(path), body: readFileSync(new URL(path, root)) }));
  return {
    drawing: readFileSync(new URL(DRAWING, root), "utf8"),
    leaves: leafPaths(root)
      .filter((path) => path !== DRAWING)
      .map((path) => ({ path: within(path), text: readFileSync(new URL(path, root), "utf8") })),
    copied: [...kit, ...fonts],
  };
}

/**
 * Returns a file's text as Prettier lays it out: with the options that its configuration gives the
 * file, and the parser that the file's path names.
 */
async function laidOut(root: URL, path: string, text: string): Promise<string> {
  const options = await resolveConfig(new URL(path, root));
  return format(text, { ...options, filepath: path });
}

/** Returns the words that head a generated file: its sources, and the command that writes it. */
function writtenFrom(sources: string): string {
  return `Written from ${sources} by \`${COMMAND}\`, never by hand.`;
}

/** The table of design tokens, the pairs whose contrast is held, and the kit's parts. */
const TABLE_FILE = `${DESIGN}/foundations/tokens.json`;
const CONTRAST_FILE = `${DESIGN}/foundations/contrast.json`;
const KIT_FILE = `${DESIGN}/components/kit.css`;

/** Returns the generated files, written from the sources under the given root. */
export async function generate(root: URL): Promise<Outcome> {
  const folders = LEAF_FOLDERS.map((folder) => `${DESIGN}/${folder}`);
  const absent = [TABLE_FILE, CONTRAST_FILE, KIT_FILE, ...folders].filter(
    (path) => !existsSync(new URL(path, root)),
  );
  if (absent.length > 0) {
    return {
      kind: "refused",
      faults: absent.map((path) => ({ path, says: `\`${path}\` does not exist` })),
    };
  }
  const source = readFileSync(new URL(TABLE_FILE, root), "utf8");
  const taken = read(source);
  if (taken.kind === "refused") {
    return { kind: "refused", faults: taken.faults.map((says) => ({ path: TABLE_FILE, says })) };
  }
  const { table } = taken;
  const needed = table.fonts.flatMap(({ file, family }) => [file, `fonts/${licenceFile(family)}`]);
  const missing = needed.filter((path) => !existsSync(new URL(`${DESIGN}/${path}`, root)));
  if (missing.length > 0) {
    return {
      kind: "refused",
      faults: missing.map((path) => ({
        path: TABLE_FILE,
        says: `\`${DESIGN}/${path}\` does not exist`,
      })),
    };
  }
  const listed = pairs(readFileSync(new URL(CONTRAST_FILE, root), "utf8"), table);
  if (listed.kind === "refused") {
    return {
      kind: "refused",
      faults: listed.faults.map((says) => ({ path: CONTRAST_FILE, says })),
    };
  }
  const kit = readFileSync(new URL(KIT_FILE, root), "utf8");
  const headed = kitHeadings(kit);
  if (headed.kind === "refused") {
    return { kind: "refused", faults: [{ path: KIT_FILE, line: headed.line, says: headed.says }] };
  }
  const sheet = kinegraphCss({
    table,
    kit,
    font: (file) => readFileSync(new URL(`${DESIGN}/${file}`, root)),
    licence: (family) =>
      readFileSync(new URL(`${DESIGN}/fonts/${licenceFile(family)}`, root), "utf8"),
  });
  const pages = [
    [GENERATED.tokensPage, "`tokens.json` and `contrast.json`", tokensPage(table, listed.pairs)],
    [GENERATED.classesPage, "`kit.css` and `tokens.json`", classesPage(table, headed.headings)],
    [GENERATED.rulesPage, "the leaves", rulesPage(leaves(root), DESIGN)],
  ] as const;
  const list = partsList(table, headed.headings, writtenFrom("`kit.css` and `tokens.json`"));
  const laid = [
    ...pages.map(([path, sources, page]) => [path, `<!-- ${writtenFrom(sources)} -->\n\n${page}`]),
    [GENERATED.pageSheet, pageCss(table, kit)],
    [GENERATED.partsList, list],
  ] as const;
  return {
    kind: "written",
    files: [
      { path: GENERATED.tokensJson, text: tokensJson(source) },
      { path: GENERATED.tokensCss, text: tokensCss(table) },
      { path: GENERATED.sheet, text: sheet },
      ...(await Promise.all(
        laid.map(async ([path, text]) => ({ path, text: await laidOut(root, path, text) })),
      )),
    ],
  };
}

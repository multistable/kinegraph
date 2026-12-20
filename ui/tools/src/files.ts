// SPDX-License-Identifier: Apache-2.0
// The design system's generated files, written from its sources as the repository holds them.
//
// Every path here is named from the repository's root. The sources are `foundations/tokens.json`,
// `components/kit.css`, and the fonts with their licences; the generated files are the canvas's
// design tokens and stylesheet. A source that does not exist is a reason that nothing is written:
// the table and the kit are looked for before the table is read, and the fonts and their licences
// once it is taken.
import { existsSync, readFileSync } from "node:fs";

import { kinegraphCss, licenceFile, tokensCss, tokensJson } from "./sheet.ts";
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
} as const;

/** A generated file: where it is, and what it holds. */
export interface Written {
  readonly path: string;
  readonly text: string;
}

/** The generated files, or each reason why they cannot be written. */
export type Outcome =
  | { readonly kind: "written"; readonly files: readonly Written[] }
  | { readonly kind: "refused"; readonly faults: readonly string[] };

/** Returns a file's text, by its path from the root given, or nothing where it does not exist. */
export function textOf(root: URL, path: string): string | undefined {
  const at = new URL(path, root);
  return existsSync(at) ? readFileSync(at, "utf8") : undefined;
}

/** The table of design tokens, and the kit's parts. */
const TABLE_FILE = `${DESIGN}/foundations/tokens.json`;
const KIT_FILE = `${DESIGN}/components/kit.css`;

/** Returns the generated files, written from the sources under the given root. */
export function generate(root: URL): Outcome {
  const absent = [TABLE_FILE, KIT_FILE].filter((path) => !existsSync(new URL(path, root)));
  if (absent.length > 0) {
    return { kind: "refused", faults: absent.map((path) => `${path} does not exist`) };
  }
  const source = readFileSync(new URL(TABLE_FILE, root), "utf8");
  const taken = read(source);
  if (taken.kind === "refused") {
    return taken;
  }
  const { table } = taken;
  const needed = table.fonts.flatMap(({ file, family }) => [file, `fonts/${licenceFile(family)}`]);
  const missing = needed.filter((path) => !existsSync(new URL(`${DESIGN}/${path}`, root)));
  if (missing.length > 0) {
    return { kind: "refused", faults: missing.map((path) => `${DESIGN}/${path} does not exist`) };
  }
  const sheet = kinegraphCss({
    table,
    kit: readFileSync(new URL(KIT_FILE, root), "utf8"),
    font: (file) => readFileSync(new URL(`${DESIGN}/${file}`, root)),
    licence: (family) =>
      readFileSync(new URL(`${DESIGN}/fonts/${licenceFile(family)}`, root), "utf8"),
  });
  return {
    kind: "written",
    files: [
      { path: GENERATED.tokensJson, text: tokensJson(source) },
      { path: GENERATED.tokensCss, text: tokensCss(table) },
      { path: GENERATED.sheet, text: sheet },
    ],
  };
}

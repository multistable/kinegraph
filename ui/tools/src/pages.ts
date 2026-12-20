// SPDX-License-Identifier: Apache-2.0
// Writes the design system's three generated pages: the design tokens (`foundations/tokens.md`),
// the kit's parts (`components/parts.md`) and the index of design rules (`design-rules.md`).
//
// Each is written from its sources alone; `files.ts` heads it with a comment that says so, so that
// a reader changes the source and not the page.
import { dirname, join, relative } from "node:path/posix";

import { measure, type Pair } from "./contrast.ts";
import { fileOf, type Leaf, links } from "./leaves.ts";
import { parts } from "./sheet.ts";
import { alias, type DesignToken, layer, type Table, value } from "./table.ts";

/**
 * Returns a cell's text, which a source holds as Markdown, as it stays in one cell of one row: each
 * line break a space, as Markdown reads a break inside a paragraph, and each `|` escaped that no
 * backslash escapes already. A `|` after a run of backslashes is escaped by the run when it is odd:
 * `\|` stays as it is, and `\\|`, whose two backslashes are one backslash, takes a third.
 */
function cell(text: string): string {
  return text.replaceAll(/\r\n?|\n/gu, " ").replaceAll(/(?<!\\)((?:\\\\)*)\|/gu, String.raw`$1\|`);
}

/** Returns a row of a Markdown table, each cell held in it. */
function row(cells: readonly string[]): string {
  return `| ${cells.map((one) => cell(one)).join(" | ")} |`;
}

/** Returns a Markdown table: its heading row, then a row for each line. */
function rows(heading: readonly string[], lines: readonly (readonly string[])[]): string {
  return [row(heading), row(heading.map(() => "---")), ...lines.map((line) => row(line))].join(
    "\n",
  );
}

/** Returns a name as code, so that none of its characters, such as `_`, is read as Markdown. */
function code(name: string): string {
  return `\`${name}\``;
}

/** Returns names as code, one after another. */
function codes(names: readonly string[]): string {
  return names.map((name) => code(name)).join(", ");
}

/** Returns a design token's value in a theme, with the alias it is written as. */
function shown(
  colours: readonly DesignToken[],
  colour: DesignToken,
  theme: "light" | "dark",
): string {
  const written = value(colour, theme);
  const name = alias(written);
  const named = colours.find((other) => other.name === name);
  return named === undefined ? `\`${written}\`` : `\`${written}\` ${shown(colours, named, theme)}`;
}

/** Returns `foundations/tokens.md`: every design token, and the contrast of every listed pair. */
export function tokensPage(table: Table, pairs: readonly Pair[]): string {
  const measured = measure(table, pairs);
  const ratios = (pair: Pair): string[] =>
    measured.filter((one) => one.pair === pair).map(({ ratio }) => ratio.toFixed(2));
  const plain = table.plain.flatMap(({ name, designTokens }) => [
    `## ${code(name)}`,
    rows(
      ["Design token", "Value", "Usage"],
      designTokens.map((one) => [`\`${one.name}\``, `\`${value(one, "light")}\``, one.usage]),
    ),
  ]);
  return [
    "# Design tokens",
    "Every design token of [`tokens.json`](tokens.json), the one source of the design tokens, and the contrast in each theme of every pair that [`contrast.json`](contrast.json) lists. An alias is shown with the value that it comes to.",
    `## ${code("color")}`,
    rows(
      ["Design token", "Layer", "Light", "Dark", "Usage"],
      table.colours.map((colour) => [
        `\`${colour.name}\``,
        layer(colour),
        shown(table.colours, colour, "light"),
        shown(table.colours, colour, "dark"),
        colour.usage,
      ]),
    ),
    "## Contrast",
    rows(
      ["Pair", "Needs", "Light", "Dark", "Draws"],
      pairs.map((pair) => [
        `\`${pair.front}\` beside \`${pair.beside}\``,
        pair.need === 0 ? "nothing: decoration" : `${pair.need} : 1`,
        ...ratios(pair),
        pair.draws,
      ]),
    ),
    `## ${code("type")}`,
    rows(
      ["Face", "Font stack"],
      table.faces.map(([face, stack]) => [code(face), code(stack)]),
    ),
    rows(
      ["Family", "File", "Weight", "Style"],
      table.fonts.map((font) => [code(font.family), code(font.file), font.weight, font.style]),
    ),
    rows(
      ["Style", "Face", "Size", "Line height", "Weight", "Letter spacing", "Usage"],
      table.styles.map((style) => [
        code(`k-${style.name}`),
        code(style.face),
        style.fontSize,
        String(style.lineHeight),
        String(style.fontWeight),
        style.letterSpacing ?? "",
        style.usage,
      ]),
    ),
    `## ${code("shadow")}`,
    rows(
      ["Design token", "Light", "Dark", "Usage"],
      table.shadows.map((shadow) => [
        `\`${shadow.name}\``,
        `\`${value(shadow, "light")}\``,
        `\`${value(shadow, "dark")}\``,
        shadow.usage,
      ]),
    ),
    ...plain,
  ].join("\n\n");
}

/**
 * Returns the kit's parts: each heading of `components/kit.css`, and the classes that it is the
 * first to name, each whole: `k-` or `is-`, then letters, digits, `-` and `_`. What comes before
 * the first heading is the part `base`.
 */
export function kitParts(kit: string): [string, string[]][] {
  const found: [string, string[]][] = [["base", []]];
  const named = new Set<string>();
  for (const line of parts(kit).split("\n")) {
    const heading = /^\/\* (.+) \*\/$/u.exec(line)?.[1];
    if (heading !== undefined) {
      found.push([heading, []]);
    }
    for (const [name] of line.matchAll(/(?<=\.)(?:k|is)-[\w-]+/gu)) {
      if (!named.has(name)) {
        named.add(name);
        found.at(-1)?.[1].push(name);
      }
    }
  }
  return found;
}

/** Returns `components/parts.md`: the type styles, then each part of the kit and its classes. */
export function partsPage(table: Table, kit: string): string {
  return [
    "# The kit's parts",
    "Each part of the kit, under its heading in [`kit.css`](kit.css), and the classes that draw it; the type styles come from [`tokens.json`](../foundations/tokens.json). [`kit.md`](kit.md) holds the design rules that the parts keep.",
    rows(
      ["Part", "Classes"],
      [
        ["type styles", codes(table.styles.map(({ name }) => `k-${name}`))],
        ...kitParts(kit).map(([part, classes]) => [part, codes(classes)]),
      ],
    ),
  ].join("\n\n");
}

/**
 * Returns a link's target, of the leaf at the path given, as it leads from the folder given: a file
 * from the leaf's folder, and an anchor alone to the leaf. An address is kept.
 */
function rehomed(target: string, path: string, folder: string): string {
  const file = fileOf(target);
  if (file === undefined && !target.startsWith("#")) {
    return target;
  }
  const to = file === undefined ? path : join(dirname(path), file);
  return `${relative(folder, to)}${target.slice(file?.length ?? 0)}`;
}

/** Returns a text of the leaf at the path given, each of its links leading from the folder given. */
function relinked(text: string, path: string, folder: string): string {
  return links(text).reduceRight(
    (done, { at, target }) =>
      `${done.slice(0, at)}${rehomed(target, path, folder)}${done.slice(at + target.length)}`,
    text,
  );
}

/**
 * Returns `design-rules.md`, which stands in the folder given: every design rule by its ID, its
 * leaf, linked from that folder, and what holds it, each link of a title or a holder leading from
 * that folder where it led from the leaf.
 */
export function rulesPage(leaves: readonly Leaf[], folder: string): string {
  return [
    "# Design rules",
    "Every design rule of the design system, by its ID: its leaf, which holds its words and its reason, and what holds it. A design rule is written once, in its leaf.",
    rows(
      ["ID", "Design rule", "Leaf", "Held by"],
      leaves.flatMap(({ path, rules }) =>
        rules.map((rule) => [
          rule.id,
          relinked(rule.title, path, folder),
          `[${relative(folder, path)}](${relative(folder, path)})`,
          relinked(rule.heldBy ?? "", path, folder),
        ]),
      ),
    ),
  ].join("\n\n");
}

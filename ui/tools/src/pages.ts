// SPDX-License-Identifier: Apache-2.0
// Writes the design system's three generated pages: the design tokens (`foundations/tokens.md`),
// the kit's classes by heading (`components/parts.md`) and the index of design rules
// (`design-rules.md`); and the list of the kit's parts that the page's packages read
// (`page/parts.json`), the same headings and classes as `components/parts.md`.
//
// Each is written from its sources alone; `files.ts` heads it with a comment that says so, so that
// a reader changes the source and not the page.
import { relative } from "node:path/posix";

import { CssSyntaxError, parse, type Rule } from "postcss";
import selectorParser from "postcss-selector-parser";

import { measure, type Pair } from "./contrast.ts";
import type { Leaf } from "./leaves.ts";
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
 * Returns the class names that a rule's selector names, as the selector parser reads them: whole
 * and unescaped. A selector that it cannot read throws the CSS parser's error, at the rule's line.
 */
function classesOf(rule: Rule): string[] {
  const names: string[] = [];
  selectorParser((selectors) => {
    selectors.walkClasses((node) => {
      names.push(node.value);
    });
  }).processSync(rule);
  return names;
}

/** The kit's headings, each with its classes; or the line of `kit.css` not read, and why. */
export type KitHeadings =
  | { readonly kind: "taken"; readonly headings: [string, string[]][] }
  | { readonly kind: "refused"; readonly line: number; readonly says: string };

/**
 * Returns each heading of `components/kit.css`, with the classes `k-` and `is-` that the rules
 * under it are the first to name, as a CSS parser reads what the sheet copies: the kit's parts, as
 * `parts` gives them, and not the head before them. A heading is written as each of the kit's is:
 * a comment at the sheet's top level, of one line, after an empty line, as the parts' first node
 * stands after the one that ends the head. A class is one that a rule's selector names, wherever
 * the rule stands; a comment names none. What comes before the first heading stands under `base`.
 * What the CSS parser or the selector parser cannot read in the parts is refused at its line of
 * the file.
 */
export function kitHeadings(kit: string): KitHeadings {
  const found: [string, string[]][] = [["base", []]];
  const named = new Set<string>();
  const copied = parts(kit);
  const head = kit.slice(0, kit.length - copied.length);
  try {
    const root = parse(copied);
    root.walk((node) => {
      const opens = node === root.first && head !== "" ? "\n\n" : "";
      const afterEmptyLine = `${opens}${node.raws.before ?? ""}`.split("\n").length > 2;
      if (
        node.type === "comment" &&
        node.parent?.type === "root" &&
        !node.text.includes("\n") &&
        afterEmptyLine
      ) {
        found.push([node.text, []]);
      }
      if (node.type === "rule") {
        for (const name of classesOf(node)) {
          if ((name.startsWith("k-") || name.startsWith("is-")) && !named.has(name)) {
            named.add(name);
            found.at(-1)?.[1].push(name);
          }
        }
      }
    });
  } catch (error) {
    if (error instanceof CssSyntaxError) {
      const line = head.split("\n").length - 1 + (error.line ?? 1);
      return {
        kind: "refused",
        line,
        says: `\`kit.css\` cannot be read at line ${line}: ${error.reason}`,
      };
    }
    throw error;
  }
  return { kind: "taken", headings: found };
}

/** Returns the type styles' classes, then each heading of the kit with the classes that it names. */
function classHeadings(
  table: Table,
  headings: readonly [string, string[]][],
): (readonly [string, readonly string[]])[] {
  return [["type styles", table.styles.map(({ name }) => `k-${name}`)], ...headings];
}

/** Returns `components/parts.md`: the type styles, then each heading of the kit and its classes. */
export function classesPage(table: Table, headings: readonly [string, string[]][]): string {
  return [
    "# The kit's classes",
    "Each heading of [`kit.css`](kit.css) after its head, and the classes that its rules are the first to name; the type styles come from [`tokens.json`](../foundations/tokens.json). [`kit.md`](kit.md) holds the design rules that the kit's parts keep.",
    rows(
      ["Heading", "Classes"],
      classHeadings(table, headings).map(([heading, classes]) => [heading, codes(classes)]),
    ),
  ].join("\n\n");
}

/**
 * Returns the list of the kit's parts, as JSON: what `components/parts.md` shows, the type styles,
 * then each heading of the kit, each with its classes, under a comment that names its sources.
 */
export function partsList(
  table: Table,
  headings: readonly [string, string[]][],
  comment: string,
): string {
  const listed = classHeadings(table, headings).map(([heading, classes]) => ({
    heading,
    classes,
  }));
  return JSON.stringify({ $comment: comment, headings: listed });
}

/**
 * Returns `design-rules.md`, which stands in the folder given: every design rule by its ID, its
 * title, its leaf, linked from that folder, and what holds it, the title and the holder as the leaf
 * writes them.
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
          rule.title,
          `[${relative(folder, path)}](${relative(folder, path)})`,
          rule.heldBy ?? "",
        ]),
      ),
    ),
  ].join("\n\n");
}

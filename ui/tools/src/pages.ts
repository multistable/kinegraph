// SPDX-License-Identifier: Apache-2.0
// Writes the design system's three generated pages: the design tokens (`foundations/tokens.md`),
// the kit's parts (`components/parts.md`) and the index of design rules (`design-rules.md`).
//
// Each is written from its sources alone; `files.ts` heads it with a comment that says so, so that
// a reader changes the source and not the page.
import { measure, type Pair } from "./contrast.ts";
import type { Leaf } from "./leaves.ts";
import { parts } from "./sheet.ts";
import { type DesignToken, layer, type Table, value } from "./table.ts";

/** Returns a row of a Markdown table, each `|` of a cell escaped. */
function row(cells: readonly string[]): string {
  return `| ${cells.map((cell) => cell.replaceAll("|", String.raw`\|`)).join(" | ")} |`;
}

/** Returns a Markdown table: its heading row, then a row for each line. */
function rows(heading: readonly string[], lines: readonly (readonly string[])[]): string {
  return [row(heading), row(heading.map(() => "---")), ...lines.map((line) => row(line))].join(
    "\n",
  );
}

/** Returns names as code, one after another. */
function codes(names: readonly string[]): string {
  return names.map((name) => `\`${name}\``).join(", ");
}

/** Returns a path from the repository's root as a path from the design system's folder. */
function inDesign(path: string): string {
  return path.replace(/^ui\/design-system\//u, "");
}

/** Returns a design token's value in a theme, with the alias it is written as. */
function shown(
  colours: readonly DesignToken[],
  colour: DesignToken,
  theme: "light" | "dark",
): string {
  const written = value(colour, theme);
  if (!written.startsWith("{")) {
    return `\`${written}\``;
  }
  const name = written.slice(1, -1);
  const named = colours.find((other) => other.name === name);
  return named === undefined ? `\`${written}\`` : `\`${written}\` ${shown(colours, named, theme)}`;
}

/** Returns `foundations/tokens.md`: every design token, and the contrast of every listed pair. */
export function tokensPage(table: Table, pairs: readonly Pair[]): string {
  const measured = measure(table, pairs);
  const ratios = (pair: Pair): string[] =>
    measured.filter((one) => one.pair === pair).map(({ ratio }) => ratio.toFixed(2));
  const plain = table.plain.flatMap(({ name, designTokens }) => [
    `## ${name}`,
    rows(
      ["Design token", "Value", "Usage"],
      designTokens.map((one) => [`\`${one.name}\``, `\`${value(one, "light")}\``, one.usage]),
    ),
  ]);
  return [
    "# Design tokens",
    "Every design token of [`tokens.json`](tokens.json), the one source of the design tokens, and the contrast in each theme of every pair that [`contrast.json`](contrast.json) lists. An alias is shown with the value that it comes to.",
    "## color",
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
    "## type",
    rows(
      ["Face", "Font stack"],
      table.faces.map(([face, stack]) => [`\`${face}\``, stack]),
    ),
    rows(
      ["Family", "File", "Weight", "Style"],
      table.fonts.map((font) => [font.family, `\`${font.file}\``, font.weight, font.style]),
    ),
    rows(
      ["Style", "Face", "Size", "Line height", "Weight", "Letter spacing", "Usage"],
      table.styles.map((style) => [
        `\`k-${style.name}\``,
        style.face,
        style.fontSize,
        String(style.lineHeight),
        String(style.fontWeight),
        style.letterSpacing ?? "",
        style.usage,
      ]),
    ),
    "## shadow",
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
 * first to name. What comes before the first heading is the part `base`.
 */
export function kitParts(kit: string): [string, string[]][] {
  const found: [string, string[]][] = [["base", []]];
  const named = new Set<string>();
  for (const line of parts(kit).split("\n")) {
    const heading = /^\/\* (.+) \*\/$/u.exec(line)?.[1];
    if (heading !== undefined) {
      found.push([heading, []]);
    }
    for (const [, name = ""] of line.matchAll(/\.((?:k|is)-[a-z0-9-]+)/gu)) {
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

/** Returns `design-rules.md`: every design rule by its ID, its leaf and what holds it. */
export function rulesPage(leaves: readonly Leaf[]): string {
  return [
    "# Design rules",
    "Every design rule of the design system, by its ID: its leaf, which holds its words and its reason, and what holds it. A design rule is written once, in its leaf.",
    rows(
      ["ID", "Design rule", "Leaf", "Held by"],
      leaves.flatMap(({ path, rules }) =>
        rules.map((rule) => [
          rule.id,
          rule.title,
          `[${inDesign(path)}](${inDesign(path)})`,
          rule.heldBy ?? "",
        ]),
      ),
    ),
  ].join("\n\n");
}

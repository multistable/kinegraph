// SPDX-License-Identifier: Apache-2.0
// Writes the canvas's design tokens and stylesheet from the table of design tokens:
// `kinegraph.css`, `tokens.css` and `tokens.json`; and the page's stylesheet, the same sheet with
// the faces by their files.
//
// A board on a Design canvas links `kinegraph.css` and nothing else. A canvas pastes a linked
// sheet's text into the board, so the sheet stands alone: the design tokens as custom properties
// for each theme, the open fonts as `data:` addresses with their licences, the type styles, and
// the kit's parts from `components/kit.css`, copied byte for byte. The law: the sheet written from
// the signed-off sources is, byte for byte, the sheet that was signed off.
import {
  alias,
  type DesignToken,
  type Font,
  layer,
  type Table,
  type Theme,
  value,
} from "./table.ts";

/** What the stylesheets are written from, besides the table. */
export interface Sources {
  readonly table: Table;
  /** `components/kit.css`, whose head comment stays in its own file. */
  readonly kit: string;
  /** A font's file, by its path in the table. */
  readonly font: (file: string) => Uint8Array;
  /** A face's licence, by its family. */
  readonly licence: (family: string) => string;
}

/** The duration that every other duration becomes under reduced motion. */
const REDUCED = "motion-reduced";
/** The type styles written in capitals, besides those of the display face. */
const CAPITALS = new Set(["button-text", "caption"]);

/** Returns the licence's file, under `fonts/`, for a face's family. */
export function licenceFile(family: string): string {
  return `OFL-${family.replaceAll(" ", "")}.txt`;
}

/** Returns a colour's value as a custom property's: an alias becomes the other's property. */
function property(colour: string): string {
  const named = alias(colour);
  return named === undefined ? colour : `var(--${named})`;
}

/** Returns a custom property for each colour, in a theme. */
function colourLines(colours: readonly DesignToken[], theme: Theme): string[] {
  return colours.map((colour) => `  --${colour.name}: ${property(value(colour, theme))};`);
}

/** Returns a custom property for each design token whose value is written as it stands, in a theme. */
function valueLines(designTokens: readonly DesignToken[], theme: Theme): string[] {
  return designTokens.map((one) => `  --${one.name}: ${value(one, theme)};`);
}

/** Returns a font face's `src`, by the font's file beside the sheet. */
function linked(font: Font): string {
  return `url('${font.file}') format('truetype')`;
}

/** Returns the lines of the font faces and of the design tokens, for each theme. */
function designTokenLines(table: Table, source: (font: Font) => string): string[] {
  const raw = table.colours.filter((colour) => layer(colour) === "raw");
  const themed = table.colours.filter((colour) => layer(colour) !== "raw");
  const durations = table.plain.find(({ name }) => name === "duration")?.designTokens ?? [];
  return [
    ...table.fonts.flatMap((font) => [
      "@font-face {",
      `  font-family: '${font.family}';`,
      `  src: ${source(font)};`,
      `  font-weight: ${font.weight};`,
      `  font-style: ${font.style};`,
      "  font-display: swap;",
      "}",
    ]),
    "",
    ":root,",
    "[data-theme='light'] {",
    "  color-scheme: light;",
    ...colourLines([...raw, ...themed], "light"),
    ...valueLines(table.shadows, "light"),
    "}",
    "",
    "[data-theme='dark'] {",
    "  color-scheme: dark;",
    ...colourLines(themed, "dark"),
    ...valueLines(table.shadows, "dark"),
    "}",
    "",
    ":root {",
    ...table.plain.flatMap(({ designTokens }) => valueLines(designTokens, "light")),
    ...table.faces.map(([face, stack]) => `  --font-${face}: ${stack};`),
    "}",
    "",
    "@media (prefers-reduced-motion: reduce) {",
    "  :root {",
    ...durations
      .filter(({ name }) => name !== REDUCED)
      .map(({ name }) => `    --${name}: var(--${REDUCED});`),
    "  }",
    "}",
  ];
}

/** Returns a class for each type style, as `k-<style>`. */
function typeLines(table: Table): string[] {
  return table.styles.map((style) => {
    const capitals = style.face === "display" || CAPITALS.has(style.name);
    const extra = [
      capitals ? " text-transform: uppercase;" : "",
      style.letterSpacing === undefined ? "" : ` letter-spacing: ${style.letterSpacing};`,
      style.name === "caption" ? " color: var(--ink-muted);" : "",
    ].join("");
    return (
      `.k-${style.name} { font-family: var(--font-${style.face}); font-size: ${style.fontSize}; ` +
      `line-height: ${style.lineHeight}; font-weight: ${style.fontWeight};${extra} margin: 0; }`
    );
  });
}

/** Returns the kit's parts: `components/kit.css` after its head comment and the empty line. */
export function parts(kit: string): string {
  const end = kit.indexOf("\n\n");
  return end === -1 ? kit : kit.slice(end + 2);
}

/** Returns the one stylesheet that a board links: the fonts inline with their licences, then the kit. */
export function kinegraphCss(sources: Sources): string {
  const head = [
    "/* kinegraph: the one stylesheet a board on a Design canvas links.",
    "   It needs no other file: a canvas pastes a linked sheet's text into the board,",
    "   so the tokens, the three open fonts (data: urls) and the kit are written in.",
    "   Generated from foundations/tokens.json: do not edit. */",
    "",
  ];
  const families = [...new Set(sources.table.fonts.map(({ family }) => family))];
  for (const family of families) {
    // Read as the signed-off sheet read it: with every line ending a line feed.
    const licence = sources.licence(family).replaceAll(/\r\n?/gu, "\n").trim();
    head.push(`/* ${family}, served unmodified as published. Its licence:`, "", licence, "*/", "");
  }
  const inline = (font: Font): string => {
    const data = Buffer.from(sources.font(font.file)).toString("base64");
    return `url('data:font/ttf;base64,${data}') format('truetype')`;
  };
  const sheet = [...designTokenLines(sources.table, inline), "", ...typeLines(sources.table)];
  return `${head.join("\n")}${sheet.join("\n")}\n\n${parts(sources.kit)}`;
}

/** Returns a font face's `src`, by the font's file, which stands in `fonts/` beside `page/`. */
function besidePage(font: Font): string {
  return `url('../${font.file}') format('truetype')`;
}

/**
 * Returns the page's stylesheet, which `ui/design-system/page/` holds: the canvas's sheet but for
 * its head and the faces' sources, which are the font files of `ui/design-system/fonts/`, beside
 * their licences, so that a build serves each face as a file of its own.
 */
export function pageCss(table: Table, kit: string): string {
  const head = [
    "/* SPDX-License-Identifier: Apache-2.0 */",
    "/* kinegraph: the page's stylesheet, which the kit's parts are drawn with. It is the canvas's",
    "   stylesheet but for this head and the faces' sources, the files of `../fonts/`, each beside",
    "   its licence. Written from foundations/tokens.json and components/kit.css: do not edit. */",
    "",
  ];
  const sheet = [...designTokenLines(table, besidePage), "", ...typeLines(table)];
  return `${head.join("\n")}${sheet.join("\n")}\n\n${parts(kit)}`;
}

/** Returns the design tokens and type styles alone, with the fonts by their files. */
export function tokensCss(table: Table): string {
  const sheet = [...designTokenLines(table, linked), "", ...typeLines(table)];
  return `/* kinegraph — generated from tokens.json */\n${sheet.join("\n")}\n`;
}

/** Returns the table as the canvas's folder holds it: its JSON, laid out again. */
export function tokensJson(source: string): string {
  return `${JSON.stringify(JSON.parse(source), null, 2)}\n`;
}

// SPDX-License-Identifier: Apache-2.0
// Reads the table of design tokens, `ui/design-system/foundations/tokens.json`, and refuses one
// that the Design System artifact would not take whole.
//
// The table is written in that artifact's own shape: every family but `type` is a list of design
// tokens, each with a name, a value and its usage. A design token's name and a face's are also a
// CSS custom property's, and a style's a class's, so none holds a dot. A colour is a hex value or an alias, `{name}`, of another colour, in three layers:
// raw (one hex value), meaning (a raw colour for each theme) and component (a meaning, or a raw
// colour where no meaning fits). An alias names a lower layer. The law: a table that `read` takes
// is one that the artifact keeps whole, and that the canvas's stylesheet writes whole, since the
// artifact drops what it cannot take and says nothing.
import { list, record, text } from "./json.ts";

/** The two themes, light first, as the table names them. */
export const THEMES = ["light", "dark"] as const;

/** A theme of the table. */
export type Theme = (typeof THEMES)[number];

/** A design token's value: one for both themes, or one for each. */
export type Value = string | { readonly light: string; readonly dark: string };

/** The three layers of the colours, each named by the first word of a colour's usage. */
export type Layer = "raw" | "meaning" | "component";

/** A design token: its name, its value and what it is used for. */
export interface DesignToken {
  readonly name: string;
  readonly value: Value;
  readonly usage: string;
}

/** A family of design tokens whose values are plain, such as `spacing`. */
export interface Family {
  readonly name: string;
  readonly designTokens: readonly DesignToken[];
}

/** A font file, and the face that it serves. */
export interface Font {
  readonly family: string;
  readonly file: string;
  readonly weight: string;
  readonly style: string;
}

/** A type style, with the face of its group where it names none of its own. */
export interface Style {
  readonly name: string;
  readonly face: string;
  readonly fontSize: string;
  readonly lineHeight: number;
  readonly fontWeight: number;
  readonly letterSpacing: string | undefined;
  readonly usage: string;
}

/** What the table holds, in its own order. */
export interface Table {
  readonly colours: readonly DesignToken[];
  readonly shadows: readonly DesignToken[];
  /** The families of plain values, such as spacing and duration. */
  readonly plain: readonly Family[];
  readonly fonts: readonly Font[];
  /** Each face's name, such as `display`, and its font stack. */
  readonly faces: readonly (readonly [string, string])[];
  readonly styles: readonly Style[];
}

/** The table, or each reason why the artifact would not take it whole. */
export type Read =
  | { readonly kind: "taken"; readonly table: Table }
  | { readonly kind: "refused"; readonly faults: readonly string[] };

const NAME = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/u;
const HEX = /^#[0-9a-f]{6}$/u;
const ALIAS = /^\{([A-Za-z0-9][A-Za-z0-9_-]{0,63})\}$/u;
const PLAIN = /^[A-Za-z0-9 #%(),./+_-]{1,200}$/u;
/** What is no family, and the families that the artifact names. */
const ABOUT = new Set(["name", "version", "meta"]);
const NAMED = new Set(["color", "type", "spacing", "radius", "shadow"]);
const MOST_FAMILIES = 12;
const MOST_DESIGN_TOKENS = 60;
/** The layers that each layer's alias may name: only a lower one, so that no alias goes round. */
const BELOW: Record<Layer, readonly Layer[]> = {
  raw: [],
  meaning: ["raw"],
  component: ["meaning", "raw"],
};

/** Returns a design token's value in a theme. */
export function value(designToken: DesignToken, theme: Theme): string {
  return typeof designToken.value === "string" ? designToken.value : designToken.value[theme];
}

/** Returns a design token's values, each once: one where both themes share it. */
function values(designToken: DesignToken): string[] {
  return [...new Set(THEMES.map((theme) => value(designToken, theme)))];
}

/** Returns the name that a colour's value aliases, or nothing where it is a value. */
export function alias(colour: string): string | undefined {
  return ALIAS.exec(colour)?.[1];
}

/** Returns a colour's layer, the first word of its usage, or nothing where it names none. */
export function layer(colour: DesignToken): Layer | undefined {
  const word = colour.usage.split(".", 1)[0]?.toLowerCase();
  return word === "raw" || word === "meaning" || word === "component" ? word : undefined;
}

/** Returns the hex value of a colour in a theme, following its aliases, or nothing. */
export function resolve(
  colours: readonly DesignToken[],
  name: string,
  theme: Theme,
): string | undefined {
  const seen = new Set<string>();
  let at = colours.find((colour) => colour.name === name);
  while (at !== undefined && !seen.has(at.name)) {
    seen.add(at.name);
    const named = alias(value(at, theme));
    if (named === undefined) {
      return value(at, theme);
    }
    at = colours.find((colour) => colour.name === named);
  }
  return undefined;
}

/** Reads a design token's value: a text, or a text for each theme where `themed`. */
function designTokenValue(raw: unknown, themed: boolean): Value | undefined {
  const plain = text(raw);
  if (plain !== undefined) {
    return plain;
  }
  const each = record(raw);
  const light = text(each?.["light"]);
  const dark = text(each?.["dark"]);
  return themed && light !== undefined && dark !== undefined ? { light, dark } : undefined;
}

/** Reads a family's design tokens, and adds a fault for each that the artifact would drop. */
function familyDesignTokens(
  name: string,
  body: unknown,
  names: Set<string>,
  faults: string[],
): DesignToken[] {
  const entries = list(record(body)?.["tokens"]);
  if (entries === undefined) {
    faults.push(`${name}: not \`{"tokens": [...]}\`: the artifact takes a list, never a map`);
    return [];
  }
  if (!NAMED.has(name) && entries.length > MOST_DESIGN_TOKENS) {
    const most = MOST_DESIGN_TOKENS;
    faults.push(`${name}: ${entries.length} design tokens, where the artifact takes ${most}`);
  }
  const taken: DesignToken[] = [];
  for (const entry of entries) {
    const fields = record(entry);
    const named = text(fields?.["name"]) ?? "";
    const usage = text(fields?.["usage"]);
    const themed = name === "color" || name === "shadow";
    const written = designTokenValue(fields?.["value"], themed);
    if (!NAME.test(named)) {
      faults.push(`${name}: \`${named}\` is no name that the artifact and a stylesheet take`);
    } else if (names.has(named)) {
      faults.push(`${name}: \`${named}\` is named twice, and the artifact keeps one`);
    }
    names.add(named);
    if (usage === undefined || written === undefined) {
      faults.push(`${name}: \`${named}\` lacks its usage, or a value for each theme`);
      continue;
    }
    taken.push({ name: named, value: written, usage });
  }
  return taken;
}

/** Adds a fault for each value that the artifact would drop from a family of plain values. */
function plainFaults(families: readonly Family[], faults: string[]): void {
  for (const { name, designTokens } of families) {
    for (const designToken of designTokens) {
      for (const plain of values(designToken)) {
        if (!PLAIN.test(plain) || /\b(?:var|url)\(/u.test(plain)) {
          faults.push(`${name}: \`${designToken.name}\` is \`${plain}\`, not one plain CSS value`);
        }
      }
    }
  }
}

/**
 * Adds a fault for each colour that is neither hex nor an alias of the layer below its own, and for
 * a raw colour with a value for each theme, since the meanings are where the themes are.
 */
function colourFaults(colours: readonly DesignToken[], faults: string[]): void {
  for (const colour of colours) {
    const own = layer(colour);
    if (own === undefined) {
      faults.push(
        `color: \`${colour.name}\`'s usage opens with no layer: Raw, Meaning or Component`,
      );
      continue;
    }
    if (own === "raw" && typeof colour.value !== "string") {
      faults.push(
        `color: \`${colour.name}\` is raw, and takes one value: a meaning takes the themes`,
      );
    }
    for (const written of values(colour)) {
      const named = alias(written);
      const target = colours.find((other) => other.name === named);
      if (named === undefined && !(HEX.test(written) && own === "raw")) {
        faults.push(
          `color: \`${colour.name}\` is \`${written}\`: a raw colour is hex, and any other an alias`,
        );
      } else if (named !== undefined && target === undefined) {
        faults.push(`color: \`${colour.name}\` names \`${named}\`, which is no colour`);
      } else if (target !== undefined && !BELOW[own].some((below) => below === layer(target))) {
        faults.push(
          `color: \`${colour.name}\` (${own}) names \`${target.name}\`, not a colour below`,
        );
      }
    }
  }
}

/** Reads the `type` family: its fonts, its faces and its styles. */
function type(body: unknown, faults: string[]): Pick<Table, "fonts" | "faces" | "styles"> {
  const fields = record(body);
  const fonts: Font[] = [];
  for (const entry of list(fields?.["fonts"]) ?? []) {
    const font = record(entry);
    const [family, file, weight, style] = ["family", "file", "weight", "style"].map((key) =>
      text(font?.[key]),
    );
    if (family === undefined || file === undefined || weight === undefined || style === undefined) {
      faults.push("type: a font lacks its family, file, weight or style");
      continue;
    }
    fonts.push({ family, file, weight, style });
  }
  const faces = Object.entries(record(fields?.["families"]) ?? {}).flatMap(([face, stack]) => {
    const written = text(stack);
    if (!NAME.test(face)) {
      faults.push(`type: \`${face}\` is no name of a face that a stylesheet takes`);
    }
    if (written === undefined) {
      faults.push(`type: the face \`${face}\` has no font stack as a text`);
    }
    return written === undefined ? [] : [[face, written] as const];
  });
  const styles = typeStyles(list(fields?.["groups"]) ?? [], faults);
  for (const { name, face } of styles) {
    if (!faces.some(([named]) => named === face)) {
      faults.push(`type: the style \`${name}\` is in the face \`${face}\`, which is none`);
    }
  }
  return { fonts, faces, styles };
}

/** Reads the type styles of each group, and adds a fault for each that a stylesheet could not write. */
function typeStyles(groups: readonly unknown[], faults: string[]): Style[] {
  const styles: Style[] = [];
  for (const entry of groups) {
    const group = record(entry);
    for (const one of list(group?.["styles"]) ?? []) {
      const style = record(one);
      const name = text(style?.["name"]);
      const face = text(style?.["family"]) ?? text(group?.["family"]);
      const [fontSize, letterSpacing, usage] = ["fontSize", "letterSpacing", "usage"].map((key) =>
        text(style?.[key]),
      );
      const lineHeight = style?.["lineHeight"];
      const fontWeight = style?.["fontWeight"];
      if (
        name === undefined ||
        face === undefined ||
        fontSize === undefined ||
        usage === undefined ||
        typeof lineHeight !== "number" ||
        typeof fontWeight !== "number"
      ) {
        faults.push("type: a style lacks its name, face, size, line height, weight or usage");
        continue;
      }
      if (style?.["letterSpacing"] !== undefined && letterSpacing === undefined) {
        faults.push(`type: the style \`${name}\` has a letter spacing that is no text`);
        continue;
      }
      if (!NAME.test(name)) {
        faults.push(`type: \`${name}\` is no name of a style that a stylesheet takes`);
      } else if (styles.some((other) => other.name === name)) {
        faults.push(`type: the style \`${name}\` is named twice`);
      }
      styles.push({ name, face, fontSize, lineHeight, fontWeight, letterSpacing, usage });
    }
  }
  return styles;
}

/** Reads the table from its text: the table, or each reason why the artifact would not take it whole. */
export function read(source: string): Read {
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch {
    return { kind: "refused", faults: ["the table is not JSON"] };
  }
  const doc = record(parsed) ?? {};
  const faults: string[] = [];
  const families = Object.keys(doc).filter((name) => !ABOUT.has(name) && name !== "type");
  const others = families.filter((name) => !NAMED.has(name));
  if (others.length > MOST_FAMILIES) {
    faults.push(
      `${others.length} families besides the artifact's own, which takes ${MOST_FAMILIES}`,
    );
  }
  if (others.includes("motion")) {
    faults.push(
      "a family named `motion`: the artifact has none; durations and easings stand alone",
    );
  }
  const themes = list(record(doc["color"])?.["themes"])?.map((theme) => record(theme)?.["id"]);
  if (JSON.stringify(themes) !== JSON.stringify(THEMES)) {
    faults.push("color: the themes are not light, then dark");
  }
  const names = new Set<string>();
  const every = families.map((name) => ({
    name,
    designTokens: familyDesignTokens(name, doc[name], names, faults),
  }));
  const colours = every.find(({ name }) => name === "color")?.designTokens ?? [];
  const shadows = every.find(({ name }) => name === "shadow")?.designTokens ?? [];
  const plain = every.filter(({ name }) => name !== "color" && name !== "shadow");
  plainFaults([...plain, { name: "shadow", designTokens: shadows }], faults);
  colourFaults(colours, faults);
  const typed = type(doc["type"], faults);
  return faults.length > 0
    ? { kind: "refused", faults }
    : { kind: "taken", table: { colours, shadows, plain, ...typed } };
}

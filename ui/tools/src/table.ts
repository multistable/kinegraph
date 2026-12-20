// SPDX-License-Identifier: Apache-2.0
// Reads the table of design tokens, `ui/design-system/foundations/tokens.json`, and refuses one
// that the Design System artifact would not keep whole, or that the canvas's stylesheet could not
// write.
//
// The law: `read` refuses a table that its schema, `schema.ts`, refuses, and the schema admits only
// what the artifact keeps and the stylesheet can write, each text built from a closed grammar of
// CSS; the checks between fields, here, refuse the rest, and run only on a table that the schema
// took, so that a field is refused once. The test "a field that the schema refuses is said once, at
// its path", in `ui/tools/tests/schema.test.ts`, holds the first half, with a field planted past
// each judgment of the schema; the test "a table whose fields disagree is refused, once for each
// disagreement", in `ui/tools/tests/table.test.ts`, holds the second. Between fields: a colour is
// hex or an alias, `{name}`, of another, in three layers, raw (one hex value), meaning (a raw
// colour for each theme) and component (a meaning, or a raw colour where no meaning fits), and an
// alias names a lower layer; every name is one design token's or one style's; a style's face is
// one of `families`; and the families and their design tokens are as many as the artifact takes.
import { ALIAS, HEX, said, TABLE, type DesignToken, type Font, type Taken } from "./schema.ts";

export type { DesignToken, Font } from "./schema.ts";

/** The two themes, light first, as the table names them. */
export const THEMES = ["light", "dark"] as const;

/** A theme of the table. */
export type Theme = (typeof THEMES)[number];

/** A design token's value: one for both themes, or one for each. */
export type Value = DesignToken["value"];

/** A colour's layer: raw, meaning or component. */
export type Layer = "raw" | "meaning" | "component";

/** A family of design tokens whose values are plain, such as `spacing`. */
export interface Family {
  readonly name: string;
  readonly designTokens: readonly DesignToken[];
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

/** The table, or each reason why it is refused. */
export type Read =
  | { readonly kind: "taken"; readonly table: Table }
  | { readonly kind: "refused"; readonly faults: readonly string[] };

/** The artifact's own families of design tokens; its `type`, of type styles, is read apart. */
const NAMED = new Set(["color", "spacing", "radius", "shadow"]);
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

/**
 * Returns a colour's layer, the first word of its usage: the schema takes only a usage that opens
 * with one of the three, so a colour that is no meaning or component is raw.
 */
export function layer(colour: DesignToken): Layer {
  const word = colour.usage.split(".", 1)[0]?.toLowerCase();
  return word === "meaning" || word === "component" ? word : "raw";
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

/**
 * Adds a fault for each colour that is neither hex nor an alias of the layer below its own, and for
 * a raw colour with a value for each theme, since the meanings are where the themes are.
 */
function colourFaults(colours: readonly DesignToken[], faults: string[]): void {
  for (const colour of colours) {
    const own = layer(colour);
    if (own === "raw" && typeof colour.value !== "string") {
      faults.push(
        `\`color\`: \`${colour.name}\` is raw, and takes one value: a meaning takes the themes`,
      );
    }
    for (const written of values(colour)) {
      const named = alias(written);
      const target = colours.find((other) => other.name === named);
      if (named === undefined && !(HEX.test(written) && own === "raw")) {
        faults.push(
          `\`color\`: \`${colour.name}\` is \`${written}\`: a raw colour is hex, and any other an alias`,
        );
      } else if (named !== undefined && target === undefined) {
        faults.push(`\`color\`: \`${colour.name}\` names \`${named}\`, which is no colour`);
      } else if (target !== undefined && !BELOW[own].some((below) => below === layer(target))) {
        faults.push(
          `\`color\`: \`${colour.name}\` (${own}) names \`${target.name}\`, not a colour below`,
        );
      }
    }
  }
}

/**
 * Returns the design tokens of each family that the schema took, by the family's name: the colours,
 * the shadows, then the plain families in the table's order. A name is looked up in the map alone,
 * so that no name reaches what an object inherits.
 */
function designTokensOf(taken: Taken): Map<string, readonly DesignToken[]> {
  const {
    name: _name,
    version: _version,
    meta: _meta,
    color,
    type: _type,
    shadow,
    ...plain
  } = taken;
  const shadows: [string, readonly DesignToken[]][] =
    shadow === undefined ? [] : [["shadow", shadow.tokens]];
  return new Map([
    ["color", color.tokens],
    ...shadows,
    ...Object.entries(plain).map(([name, held]): [string, readonly DesignToken[]] => [
      name,
      held.tokens,
    ]),
  ]);
}

/** Adds a fault for each family past the artifact's counts, and each name given twice. */
function familyFaults(
  families: ReadonlyMap<string, readonly DesignToken[]>,
  faults: string[],
): void {
  const others = [...families.keys()].filter((name) => !NAMED.has(name));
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
  const names = new Set<string>();
  for (const [name, designTokens] of families) {
    if (!NAMED.has(name) && designTokens.length > MOST_DESIGN_TOKENS) {
      const most = MOST_DESIGN_TOKENS;
      faults.push(
        `\`${name}\`: ${designTokens.length} design tokens, where the artifact takes ${most}`,
      );
    }
    for (const { name: named } of designTokens) {
      if (names.has(named)) {
        faults.push(`\`${name}\`: \`${named}\` is named twice, and the artifact keeps one`);
      }
      names.add(named);
    }
  }
}

/** Returns the type styles, each in its face, and adds a fault for each in no face or named twice. */
function typeStyles(taken: Taken, faults: string[]): Style[] {
  const faces = new Set(Object.keys(taken.type.families));
  const styles: Style[] = [];
  for (const group of taken.type.groups) {
    for (const {
      name,
      family,
      fontSize,
      lineHeight,
      fontWeight,
      letterSpacing,
      usage,
    } of group.styles) {
      const face = family ?? group.family;
      if (!faces.has(face)) {
        faults.push(`\`type\`: the style \`${name}\` is in the face \`${face}\`, which is none`);
      }
      if (styles.some((other) => other.name === name)) {
        faults.push(`\`type\`: the style \`${name}\` is named twice`);
      }
      styles.push({ name, face, fontSize, lineHeight, fontWeight, letterSpacing, usage });
    }
  }
  return styles;
}

/** Reads the table from its text: the table, or each reason why it is refused. */
export function read(source: string): Read {
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch {
    return { kind: "refused", faults: ["the table is not JSON"] };
  }
  const checked = TABLE.safeParse(parsed);
  if (!checked.success) {
    return { kind: "refused", faults: checked.error.issues.map((issue) => said(issue)) };
  }
  const taken = checked.data;
  const faults: string[] = [];
  const families = designTokensOf(taken);
  familyFaults(families, faults);
  const colours = taken.color.tokens;
  colourFaults(colours, faults);
  const styles = typeStyles(taken, faults);
  const plain = [...families]
    .filter(([name]) => name !== "color" && name !== "shadow")
    .map(([name, designTokens]) => ({ name, designTokens }));
  const table = {
    colours,
    shadows: families.get("shadow") ?? [],
    plain,
    fonts: taken.type.fonts,
    faces: Object.entries(taken.type.families),
    styles,
  };
  return faults.length > 0 ? { kind: "refused", faults } : { kind: "taken", table };
}

// SPDX-License-Identifier: Apache-2.0
// What the check `boards` holds: whether a board of a canvas is drawn on the system, as the leaf
// `ui/design-system/canvases/drawing.md` says.
//
// A board is a canvas's `<name>.dc.html`. It links the canvas's stylesheet and the canvas's script
// alone; every colour, face and design token that it reads is the stylesheet's, and every part `k-`
// that it names is the kit's; every size of type is on the type scale; and a class that its own
// `<style>` defines, past the scaffold that every board draws itself in, is an
// addition to the system, which a post-it names. A canvas writes a board in one form, and this reads
// that form as text.
import type { Table } from "./table.ts";

/** A fault of a board: the word of the design rule that it breaks, its line, and what is wrong. */
export interface Fault {
  readonly rule: string;
  readonly line: number;
  readonly says: string;
}

/**
 * What a board is drawn with: the design tokens that the stylesheet declares, the parts that the kit
 * defines, and the type scale.
 */
export interface System {
  readonly declared: ReadonlySet<string>;
  readonly classes: ReadonlySet<string>;
  readonly sizes: ReadonlySet<string>;
}

/** What a board links: the canvas's stylesheet, which it must, and the canvas's script. */
export const SHEET = "ds/kinegraph/kinegraph.css";
const LINKED = new Set([SHEET, "./support.js"]);

/**
 * The scaffold: the classes that every board draws itself in, its sheet, heads, rows, notes and
 * post-its.
 */
export const SCAFFOLD = new Set(
  [
    ["sheet", "head", "head-l", "head-sq", "head-sub", "refs", "note", "prose", "specimen-band"],
    ["grid", "row", "col", "cell", "line", "moved", "moved-col", "now", "arrow", "postit"],
  ].flat(),
);

/**
 * The one class `k-` that the signed-off boards name and the kit defines nowhere: pending is drawn
 * as the bare node. `ui/design-system/canvases/system/sign-off.md` lists it among the kit's
 * departures, and no other class is let through.
 */
const UNDEFINED_SIGNED_OFF = new Set(["k-node--pending"]);

/** The heading of a post-it that names an addition to the system. */
export const ADDITION = "Addition to the system";

/** The mend of each design rule's fault, said after it. */
export const MENDS: Readonly<Record<string, string>> = {
  "board-links": `link \`${SHEET}\` and \`./support.js\` alone, and nothing on the web`,
  "board-colour": "take the colour from a design token, as `var(--…)`",
  "board-face": "take the face from a design token, as `var(--font-…)`",
  "board-size": "take a size of the type scale, in `ui/design-system/foundations/tokens.json`",
  "board-token": "read a design token that `kinegraph.css` declares, or declare it on the board",
  "board-addition": `name the class in a post-it headed "${ADDITION}"`,
  "board-part": "name a part that `kinegraph.css` defines, or draw it as an addition",
};

const STYLE = /<style>([\s\S]*?)<\/style>/gu;
const ATTRIBUTE = /\sstyle="([^"]*)"/gu;
const COMMENT = /\/\*[\s\S]*?\*\//gu;
const BODY = /\{([^{}]*)\}/gu;
const DECLARATION = /(-{0,2}[a-z][a-z-]*)\s*:\s*([^;]+)/gu;
const LINK = /<(?:link|script)\b[^>]*?\b(?:href|src)="([^"]*)"/gu;
/** An address on the web, an import, or a `url()` of anything but a part of the board itself. */
const OUTSIDE = /https?:\/\/(?!www\.w3\.org\/)|@import\b|\burl\((?!\s*["']?#)/gu;
const RAW_COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/iu;
const COLOUR_PROPERTY =
  /^(?:color|fill|stroke|background-color|(?:border(?:-[a-z]+)?|outline|caret|accent)-color)$/u;
const NO_COLOUR = new Set(["currentcolor", "transparent", "inherit", "none"]);
const FACE = /(?:^inherit|var\(--font-[\w-]+\))$/u;
const SHORTHAND_SIZE = /(\S+)\s+var\(--font-/u;
const READ = /var\(--([\w-]+)/gu;
const POST_IT = /<div class="postit">([\s\S]*?)<\/div>/gu;
const QUOTED = /"[^"]*"|'[^']*'/gu;
const SELECTOR_CLASS = /\.(-?[A-Za-z_][\w-]*)/gu;

/** A declaration of a board's styles: its property, its value, and where it stands. */
interface Declaration {
  readonly property: string;
  readonly value: string;
  readonly at: number;
}

/** Returns the system that the boards are drawn with, from the canvas's stylesheet and the table. */
export function system(sheet: string, table: Table): System {
  const declared = [...sheet.matchAll(/(?<![\w-])--([\w-]+)\s*:/gu)];
  return {
    declared: new Set(declared.map(([, name = ""]) => name)),
    classes: new Set([...sheet.matchAll(/\.(k-[\w-]+)/gu)].map(([, name = ""]) => name)),
    sizes: new Set(table.styles.map(({ fontSize }) => fontSize)),
  };
}

/** Returns a text with each comment blanked, so that every offset in it stays where it was. */
function blanked(text: string): string {
  return text.replaceAll(COMMENT, (comment) => comment.replaceAll(/[^\n]/gu, " "));
}

/** Returns each block of a board's styles, with the offset where it starts. */
function blocks(source: string): (readonly [string, number])[] {
  const sheets = [...source.matchAll(STYLE)].flatMap((style) =>
    [...blanked(style[1] ?? "").matchAll(BODY)].map(
      (rule) => [rule[1] ?? "", style.index + "<style>".length + rule.index + 1] as const,
    ),
  );
  const inline = [...source.matchAll(ATTRIBUTE)].map(
    (style) => [style[1] ?? "", style.index + style[0].indexOf('"') + 1] as const,
  );
  return [...sheets, ...inline];
}

/** Returns every declaration of a board: in its `<style>`, and in each `style` of an element. */
function declarations(source: string): Declaration[] {
  return blocks(source).flatMap(([body, start]) =>
    [...body.matchAll(DECLARATION)].map((found) => ({
      property: found[1] ?? "",
      value: (found[2] ?? "").trim(),
      at: start + found.index,
    })),
  );
}

/** Returns the faults of one declaration: a colour, a face, a size or a design token not the stylesheet's. */
function declarationFaults(
  { property, value }: Declaration,
  drawn: System,
  own: ReadonlySet<string>,
): (readonly [string, string])[] {
  const faults: (readonly [string, string])[] = [];
  const plain = !value.startsWith("var(--") && !NO_COLOUR.has(value.toLowerCase());
  if (RAW_COLOUR.test(value) || (COLOUR_PROPERTY.test(property) && plain)) {
    faults.push(["board-colour", `\`${property}\` is a colour of the board's own, ${value}`]);
  }
  if ((property === "font-family" || property === "font") && !FACE.test(value)) {
    faults.push(["board-face", `\`${property}\` names a face of the board's own, ${value}`]);
  }
  const size = property === "font" ? SHORTHAND_SIZE.exec(value)?.[1] : undefined;
  const written = property === "font-size" ? value : size?.split("/")[0];
  if (written !== undefined && !written.startsWith("var(") && !drawn.sizes.has(written)) {
    faults.push(["board-size", `${written} is not on the type scale`]);
  }
  for (const [, name = ""] of value.matchAll(READ)) {
    if (!drawn.declared.has(name) && !own.has(name)) {
      faults.push(["board-token", `--${name} is no design token of the stylesheet`]);
    }
  }
  return faults;
}

/** Returns the classes that a board's own `<style>` defines, each with the offset of its first. */
function ownClasses(source: string): Map<string, number> {
  const found = new Map<string, number>();
  for (const style of source.matchAll(STYLE)) {
    const selectors = blanked(style[1] ?? "")
      .replaceAll(BODY, (body) => " ".repeat(body.length))
      .replaceAll(QUOTED, (quoted) => " ".repeat(quoted.length));
    for (const named of selectors.matchAll(SELECTOR_CLASS)) {
      const name = named[1] ?? "";
      if (!found.has(name)) {
        found.set(name, style.index + "<style>".length + named.index);
      }
    }
  }
  return found;
}

/** Returns each class `k-` that a board names and the kit does not define, with where it is first named. */
function unknownParts(source: string, drawn: System): Map<string, number> {
  const found = new Map<string, number>();
  for (const named of source.matchAll(/\sclass="([^"]*)"/gu)) {
    for (const name of (named[1] ?? "").split(/\s+/u)) {
      const unknown = !drawn.classes.has(name) && !UNDEFINED_SIGNED_OFF.has(name);
      if (name.startsWith("k-") && unknown && !found.has(name)) {
        found.set(name, named.index);
      }
    }
  }
  return found;
}

/** Returns each fault of a board, in the order of its lines. */
export function boardFaults(source: string, drawn: System): Fault[] {
  const line = (at: number): number => source.slice(0, at).split("\n").length;
  const faults: Fault[] = [];
  const say = (rule: string, at: number, says: string): void => {
    faults.push({ rule, line: line(at), says });
  };
  const links = [...source.matchAll(LINK)];
  if (!links.some(([, target]) => target === SHEET)) {
    say("board-links", 0, `the board does not link the canvas's stylesheet, \`${SHEET}\``);
  }
  for (const link of links.filter(([, target = ""]) => !LINKED.has(target))) {
    say("board-links", link.index, `the board links ${link[1] ?? ""}`);
  }
  for (const outside of source.matchAll(OUTSIDE)) {
    say("board-links", outside.index, `the board reaches outside itself, by ${outside[0]}`);
  }
  const found = declarations(source);
  const own = new Set(
    found
      .filter(({ property }) => property.startsWith("--"))
      .map(({ property }) => property.slice(2)),
  );
  for (const declaration of found) {
    for (const [rule, says] of declarationFaults(declaration, drawn, own)) {
      say(rule, declaration.at, says);
    }
  }
  const named = [...source.matchAll(POST_IT)]
    .map(([, text = ""]) => text)
    .filter((text) => text.includes(ADDITION));
  for (const [name, at] of ownClasses(source)) {
    if (!SCAFFOLD.has(name) && !named.some((text) => text.includes(name))) {
      say("board-addition", at, `the class \`${name}\` is an addition, and no post-it names it`);
    }
  }
  for (const [name, at] of unknownParts(source, drawn)) {
    say("board-part", at, `the class \`${name}\` is no part of the kit`);
  }
  return faults.toSorted((one, other) => one.line - other.line);
}

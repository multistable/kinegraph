// SPDX-License-Identifier: Apache-2.0
// What the check `boards` holds: whether a board of a canvas is drawn on the system, as the leaf
// `ui/design-system/canvases/drawing.md` says.
//
// A board is a canvas's `<name>.dc.html`. It links the canvas's stylesheet and the canvas's script
// alone; every colour, face and design token that it reads is the stylesheet's, and every part `k-`
// that it names is the kit's; every size of type is on the type scale; and a class that its own
// `<style>` defines, past the scaffold that every board draws itself in, is an addition to the
// system, which a post-it names. Parsers read the board, and this holds the design rules' policy
// alone: parse5 reads the HTML as a browser does, postcss each `<style>` and `style` attribute, the
// selector parser each selector, and the parsers of `@csstools` each value, so that a colour is
// what CSS reads as one. CSS that a parser cannot read is refused at its line, and the rest of its
// block is not read.
import { color } from "@csstools/css-color-parser";
import {
  type ComponentValue,
  type FunctionNode,
  isCommentNode,
  isFunctionNode,
  isSimpleBlockNode,
  isTokenNode,
  isWhitespaceNode,
  parseListOfComponentValues,
} from "@csstools/css-parser-algorithms";
import {
  isTokenComma,
  isTokenDelim,
  isTokenIdent,
  isTokenNumeric,
  isTokenString,
  isTokenURL,
  tokenize,
} from "@csstools/css-tokenizer";
import { type DefaultTreeAdapterMap, html, parse as parseHtml } from "parse5";
import { CssSyntaxError, parse as parseCss, type Root, type Rule } from "postcss";
import selectorParser from "postcss-selector-parser";

import type { Table } from "./table.ts";

type Element = DefaultTreeAdapterMap["element"];
type ParentNode = DefaultTreeAdapterMap["parentNode"];
type ChildNode = DefaultTreeAdapterMap["childNode"];

/** The canvas's stylesheet, as a board links it. */
export const SHEET = "ds/kinegraph/kinegraph.css";

/** The heading of a post-it that names an addition to the system. */
export const ADDITION = "Addition to the system";

/** The mend of each fault, by its title: a design rule's word, or `refused` for unreadable CSS. */
export const MENDS = {
  "board-links": `link \`${SHEET}\` and \`./support.js\` alone, and nothing on the web`,
  "board-colour": "take the colour from a design token, as `var(--…)`",
  "board-face": "take the face from a design token, as `var(--font-…)`",
  "board-size": "take a size of the type scale, in `ui/design-system/foundations/tokens.json`",
  "board-token": "read a design token that `kinegraph.css` declares, or declare it on the board",
  "board-addition": `name the class in a post-it headed "${ADDITION}"`,
  "board-part": "name a part that `kinegraph.css` defines, or draw it as an addition",
  refused: "write the CSS so that a parser reads it, from the line said",
} as const;

/** What a fault is titled. */
export type Title = keyof typeof MENDS;

/** A fault of a board: its title, its line, and what is wrong. */
export interface Fault {
  readonly title: Title;
  readonly line: number;
  readonly says: string;
}

/**
 * What a board is drawn with: the custom properties that the stylesheet declares, `--` and all;
 * every class that it names, which is what the kit defines; and the type scale.
 */
export interface System {
  readonly declared: ReadonlySet<string>;
  readonly classes: ReadonlySet<string>;
  readonly sizes: ReadonlySet<string>;
}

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
 * The one class `k-` that signed-off boards name and the kit defines nowhere, pending being drawn
 * as the bare node, and the boards that name it, by path. `ui/design-system/canvases/departures.md`
 * states both, and no other class or board is let through.
 */
const PENDING = "k-node--pending";
const NAMING_PENDING = new Set(
  ["S05-Motion", "S06-Nodes", "S07-Edges", "S12-Keyboard", "S14-RunLight", "S15-RunDark"].map(
    (name) => `ui/design-system/canvases/system/${name}.dc.html`,
  ),
);

/** Where a board's addresses are resolved from, so that `support.js` and `./support.js` are one. */
const BASE = "file:///canvas/board.dc.html";
const SHEET_ADDRESS = new URL(SHEET, BASE).href;
/** The addresses that a board may lead to: the canvas's stylesheet and the canvas's script. */
const LINKED = new Set([SHEET_ADDRESS, new URL("./support.js", BASE).href]);
/** The attributes by which an element loads or leads to an address. */
const LEADS = new Set(["href", "src", "srcset", "poster", "data", "action", "formaction", "ping"]);
/** SVG's attributes of colour, face and size, read as the declarations that they are. */
const PRESENTATION = new Set(
  ["fill", "stroke", "stop-color", "flood-color", "lighting-color", "color"].concat(
    "font-family",
    "font-size",
  ),
);
/** The keywords that every property takes. */
const WIDE = new Set(["inherit", "initial", "unset", "revert", "revert-layer"]);

/** A declaration of a board: its property, its value, and its line. */
interface Declaration {
  readonly property: string;
  readonly value: string;
  readonly line: number;
}

/** A class that a board names, and the line where it names it. */
interface Named {
  readonly name: string;
  readonly line: number;
}

/** Returns the classes that a rule's selector names, each with its line in the rule's own text. */
function classesOf(rule: Rule): Named[] {
  const named: Named[] = [];
  selectorParser((selectors) => {
    selectors.walkClasses((node) => {
      named.push({ name: node.value, line: node.source?.start?.line ?? 1 });
    });
  }).processSync(rule);
  return named;
}

/** Returns the system the boards are drawn with, from the canvas's stylesheet and the table. */
export function system(sheet: string, table: Table): System {
  const root = parseCss(sheet);
  const declared = new Set<string>();
  root.walkDecls(({ prop }) => {
    if (prop.startsWith("--")) {
      declared.add(prop);
    }
  });
  const classes = new Set<string>();
  root.walkRules((rule) => {
    for (const { name } of classesOf(rule)) {
      classes.add(name);
    }
  });
  return { declared, classes, sizes: new Set(table.styles.map(({ fontSize }) => fontSize)) };
}

/** Returns every element under a node, in the order of the source, a template's content too. */
function elements(node: ParentNode): Element[] {
  return node.childNodes.flatMap((child) =>
    "tagName" in child ? [child, ...elements("content" in child ? child.content : child)] : [],
  );
}

/** Returns the text that a node holds. */
function textOf(node: ChildNode): string {
  if (node.nodeName === "#text" && "value" in node) {
    return node.value;
  }
  return "childNodes" in node ? node.childNodes.map(textOf).join("") : "";
}

/** Returns the classes of an element's `class`, split on ASCII whitespace, as HTML splits them. */
function classList(element: Element): string[] {
  const value = element.attrs.find(
    ({ name, prefix }) => name === "class" && prefix === undefined,
  )?.value;
  return (value ?? "").split(/[\t\n\f\r ]+/u).filter((name) => name !== "");
}

/** Returns the line of an element's attribute. */
function lineOf(element: Element, name: string, prefix?: string): number {
  const key = prefix === undefined ? name : `${prefix}:${name}`;
  return element.sourceCodeLocation?.attrs?.[key]?.startLine ?? 1;
}

/** Returns the values of a text, as CSS reads them. */
function valuesOf(text: string): ComponentValue[] {
  return parseListOfComponentValues(tokenize({ css: text }));
}

/** Returns the values that are neither space nor a comment. */
function significant(values: readonly ComponentValue[]): ComponentValue[] {
  return values.filter((value) => !isWhitespaceNode(value) && !isCommentNode(value));
}

/** Returns the values that a function or a block holds, or none. */
function inside(value: ComponentValue): ComponentValue[] {
  return isFunctionNode(value) || isSimpleBlockNode(value) ? value.value : [];
}

/** Returns the keyword that a value is, in lower case, or nothing. */
function keyword(value: ComponentValue | undefined): string | undefined {
  return value !== undefined && isTokenNode(value) && isTokenIdent(value.value)
    ? value.value[4].value.toLowerCase()
    : undefined;
}

/** Whether a value is a call of the function named. */
function calls(value: ComponentValue | undefined, name: string): value is FunctionNode {
  return value !== undefined && isFunctionNode(value) && value.getName().toLowerCase() === name;
}

/** Returns each colour that CSS reads among values, nested ones too, but not a colour's parts. */
function colours(values: readonly ComponentValue[]): ComponentValue[] {
  return values.flatMap((value) => {
    if (color(value) === false) {
      return colours(inside(value));
    }
    return keyword(value) === "transparent" ? [] : [value];
  });
}

/** Returns each `var()` among values, nested ones too. */
function reads(values: readonly ComponentValue[]): FunctionNode[] {
  return values.flatMap((value) => [
    ...(calls(value, "var") ? [value] : []),
    ...reads(inside(value)),
  ]);
}

/** Returns each address that a `url()` among values names, quoted or not. */
function addresses(values: readonly ComponentValue[]): string[] {
  return values.flatMap((value) => {
    if (isTokenNode(value) && isTokenURL(value.value)) {
      return [value.value[4].value];
    }
    const [quoted] = significant(inside(value));
    if (calls(value, "url")) {
      return [
        quoted !== undefined && isTokenNode(quoted) && isTokenString(quoted.value)
          ? quoted.value[4].value
          : "",
      ];
    }
    return addresses(inside(value));
  });
}

/** Returns each address that a `url()` among values names, but a part of the board itself. */
function outside(values: readonly ComponentValue[]): string[] {
  return addresses(values).filter((address) => !address.startsWith("#"));
}

/** What the parsers read of a board, and the faults that the reading finds. */
interface Read {
  readonly declarations: Declaration[];
  /** The classes of its elements' `class`. */
  readonly named: Named[];
  /** The classes of its own `<style>`'s selectors. */
  readonly defined: Named[];
  /** The text after the heading of each post-it that names additions. */
  readonly postIts: string[];
  readonly faults: Fault[];
}

/** Reads a block of CSS that starts at a line, or says where a parser stops reading it. */
function readCss(read: Read, text: string, start: number, walk: (root: Root) => void): void {
  try {
    walk(parseCss(text));
  } catch (error) {
    if (!(error instanceof CssSyntaxError)) {
      throw error;
    }
    const says = `the board's CSS cannot be read: ${error.reason}`;
    read.faults.push({ title: "refused", line: start + (error.line ?? 1) - 1, says });
  }
}

/** Reads an element's attributes: what each leads to, its own `style`, and SVG's of colour. */
function readAttributes(read: Read, element: Element): void {
  for (const { name, prefix, value } of element.attrs) {
    const line = lineOf(element, name, prefix);
    if (LEADS.has(name) && !value.startsWith("#")) {
      const address = URL.parse(value, BASE)?.href;
      if (name === "srcset" || address === undefined || !LINKED.has(address)) {
        read.faults.push({ title: "board-links", line, says: `the board links ${value}` });
      }
    }
    if (name === "style" && prefix === undefined) {
      readCss(read, value, line, (root) => {
        root.walkDecls(({ prop, value: written, source }) => {
          const at = line + (source?.start?.line ?? 1) - 1;
          read.declarations.push({ property: prop, value: written, line: at });
        });
      });
    }
    if (PRESENTATION.has(name) && element.namespaceURI === html.NS.SVG) {
      read.declarations.push({ property: name, value, line });
    }
  }
}

/** Reads a `<style>`: its declarations, its imports and addresses, and its selectors' classes. */
function readStyle(read: Read, element: Element): void {
  const start = element.sourceCodeLocation?.startTag?.endLine ?? 1;
  readCss(read, element.childNodes.map((node) => textOf(node)).join(""), start, (root) => {
    root.walk((node) => {
      const line = start + (node.source?.start?.line ?? 1) - 1;
      if (node.type === "decl") {
        read.declarations.push({ property: node.prop, value: node.value, line });
      }
      if (node.type === "atrule" && node.name.toLowerCase() === "import") {
        read.faults.push({ title: "board-links", line, says: `the board imports ${node.params}` });
      } else if (node.type === "atrule") {
        read.faults.push(
          ...outside(valuesOf(node.params)).map((address) => reaches(line, address)),
        );
      }
      if (node.type === "rule") {
        for (const found of classesOf(node)) {
          read.defined.push({ name: found.name, line: line + found.line - 1 });
        }
      }
    });
  });
}

/** Returns the fault of an address that a `url()` reaches. */
function reaches(line: number, address: string): Fault {
  return { title: "board-links", line, says: `the board reaches ${address} by \`url()\`` };
}

/** Whether an element links the canvas's stylesheet: a `<link>` whose `rel` holds `stylesheet`. */
function linksSheet(element: Element): boolean {
  const rel = element.attrs.find(({ name }) => name === "rel")?.value.toLowerCase() ?? "";
  const href = element.attrs.find(({ name }) => name === "href")?.value ?? "";
  const stylesheet = rel.split(/[\t\n\f\r ]+/u).includes("stylesheet");
  return element.tagName === "link" && stylesheet && URL.parse(href, BASE)?.href === SHEET_ADDRESS;
}

/** Returns the text after the heading of a post-it that names additions, or nothing. */
function additionsOf(element: Element): string | undefined {
  const heading = element.childNodes.find((child) => "tagName" in child);
  if (!classList(element).includes("postit") || heading === undefined) {
    return undefined;
  }
  const after = element.childNodes.slice(element.childNodes.indexOf(heading) + 1);
  return textOf(heading).trim() === ADDITION
    ? after.map((node) => textOf(node)).join("")
    : undefined;
}

/** Returns what the parsers read of a board, with the faults of its links and of unreadable CSS. */
function readBoard(source: string): Read {
  const read: Read = { declarations: [], named: [], defined: [], postIts: [], faults: [] };
  let linked = false;
  for (const element of elements(parseHtml(source, { sourceCodeLocationInfo: true }))) {
    readAttributes(read, element);
    const line = lineOf(element, "class");
    read.named.push(...classList(element).map((name) => ({ name, line })));
    linked ||= linksSheet(element);
    const additions = additionsOf(element);
    if (additions !== undefined) {
      read.postIts.push(additions);
    }
    if (element.tagName === "style") {
      readStyle(read, element);
    }
  }
  if (!linked) {
    const says = `the board does not link the canvas's stylesheet, \`${SHEET}\``;
    read.faults.push({ title: "board-links", line: 1, says });
  }
  return read;
}

/** Returns the faults of one declaration: an address, a colour, a design token, a face, a size. */
function declarationFaults(
  { property: written, value, line }: Declaration,
  drawn: System,
  own: ReadonlySet<string>,
): Fault[] {
  const property = written.startsWith("--") ? written : written.toLowerCase();
  const values = valuesOf(value);
  const faults = outside(values).map((address) => reaches(line, address));
  for (const found of colours(values)) {
    const says = `\`${property}\` is a colour of the board's own, ${found.toString()}`;
    faults.push({ title: "board-colour", line, says });
  }
  for (const call of reads(values)) {
    const name = significant(call.value)[0]?.toString() ?? "";
    if (!drawn.declared.has(name) && !own.has(name)) {
      faults.push({
        title: "board-token",
        line,
        says: `${name} is no design token of the stylesheet`,
      });
    }
  }
  const top = significant(values);
  const font = property === "font" ? fontOf(top) : undefined;
  const face = property === "font-family" ? top : font?.face;
  const size = property === "font-size" ? top : font?.size;
  const wide = top.length === 1 && WIDE.has(keyword(top[0]) ?? "");
  if (face !== undefined && !wide && !token(face, drawn, "--font-")) {
    const says = `\`${property}\` names a face of the board's own, ${value}`;
    faults.push({ title: "board-face", line, says });
  }
  const onScale = size?.length === 1 && drawn.sizes.has(size.map(String).join(""));
  if (size !== undefined && !wide && !onScale && !token(size, drawn, "--")) {
    const says = `${size.map(String).join(" ")} is not on the type scale`;
    faults.push({ title: "board-size", line, says });
  }
  return faults;
}

/** Returns the faults of a board's classes: an addition no post-it names, a part not the kit's. */
function classFaults(path: string, { named, defined, postIts }: Read, drawn: System): Fault[] {
  const faults: Fault[] = [];
  const additions = postIts.map((text) => text.split(/[^\p{L}\p{N}_-]+/u));
  for (const { name, line } of first(defined)) {
    const kit = drawn.classes.has(name) || name.startsWith("k-");
    if (!SCAFFOLD.has(name) && !kit && !additions.some((words) => words.includes(name))) {
      const says = `the class \`${name}\` is an addition, and no post-it names it`;
      faults.push({ title: "board-addition", line, says });
    }
  }
  for (const { name, line } of first([...defined, ...named])) {
    const signedOff = name === PENDING && NAMING_PENDING.has(path);
    if (name.startsWith("k-") && !drawn.classes.has(name) && !signedOff) {
      faults.push({
        title: "board-part",
        line,
        says: `the class \`${name}\` is no part of the kit`,
      });
    }
  }
  return faults;
}

/** Returns each fault of a board, named by its path from the root, in the order of its lines. */
export function boardFaults(path: string, source: string, drawn: System): Fault[] {
  const read = readBoard(source);
  const own = new Set(
    read.declarations.map(({ property }) => property).filter((name) => name.startsWith("--")),
  );
  return [
    ...read.faults,
    ...read.declarations.flatMap((declaration) => declarationFaults(declaration, drawn, own)),
    ...classFaults(path, read, drawn),
  ].toSorted((one, other) => one.line - other.line);
}

/** Returns each class once, at the first line that names it. */
function first(named: readonly Named[]): Named[] {
  const seen = new Map<string, Named>();
  for (const one of named.toSorted((a, b) => a.line - b.line)) {
    if (!seen.has(one.name)) {
      seen.set(one.name, one);
    }
  }
  return [...seen.values()];
}

/**
 * Returns the size and the face of a `font`. The size stands before `/`, or else it is the last
 * value, but the last of all, that is a number, a length or a function, but a `var()` that a comma
 * follows, which is a face of a list. The face is all that follows the line height, or the size.
 */
function fontOf(top: readonly ComponentValue[]): {
  size: ComponentValue[] | undefined;
  face: ComponentValue[];
} {
  const slash = top.findIndex(
    (value) => isTokenNode(value) && isTokenDelim(value.value) && value.value[4].value === "/",
  );
  const listed = (at: number): boolean => {
    const next = top[at + 1];
    return next !== undefined && isTokenNode(next) && isTokenComma(next.value);
  };
  const sized = (value: ComponentValue, at: number): boolean =>
    at < top.length - 1 &&
    ((isTokenNode(value) && isTokenNumeric(value.value)) ||
      (isFunctionNode(value) && !(calls(value, "var") && listed(at))));
  const sizeAt = slash >= 0 ? slash - 1 : top.findLastIndex(sized);
  const size = top[sizeAt];
  const face = top.slice(slash >= 0 ? slash + 2 : sizeAt + 1);
  return { size: size === undefined ? undefined : [size], face };
}

/** Whether values are one `var()` of a design token that the stylesheet declares, so started. */
function token(values: readonly ComponentValue[], drawn: System, start: string): boolean {
  const [one] = values;
  const held = calls(one, "var") ? significant(one.value) : [];
  const name = held[0]?.toString() ?? "";
  return (
    values.length === 1 && held.length === 1 && name.startsWith(start) && drawn.declared.has(name)
  );
}

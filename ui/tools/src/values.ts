// SPDX-License-Identifier: Apache-2.0
// The values of CSS as the parsers of `@csstools` read them, for the check `boards`: the colours,
// the `var()`s and the addresses among a declaration's values, nested ones too, and a `font`'s size
// and face. What a board may hold of them is `ui/tools/src/boards.ts`'s to say.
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
  isTokenIdent,
  isTokenNumeric,
  isTokenString,
  isTokenURL,
  tokenize,
} from "@csstools/css-tokenizer";

/**
 * The colour functions that the check `boards` reads, not every one of CSS: a call of one is a
 * colour, resolved or not, for a tint is a new colour.
 */
const COLOUR_FUNCTIONS = new Set(
  "rgb rgba hsl hsla hwb lab lch oklab oklch color color-mix contrast-color".split(" "),
);

/** Returns the values of a text, as CSS reads them. */
export function valuesOf(text: string): ComponentValue[] {
  return parseListOfComponentValues(tokenize({ css: text }));
}

/** Returns the values that are neither space nor a comment. */
export function significant(values: readonly ComponentValue[]): ComponentValue[] {
  return values.filter((value) => !isWhitespaceNode(value) && !isCommentNode(value));
}

/** Returns the values that a function or a block holds, or none. */
function inside(value: ComponentValue): ComponentValue[] {
  return isFunctionNode(value) || isSimpleBlockNode(value) ? value.value : [];
}

/** Returns the keyword that a value is, in lower case, or nothing. */
export function keyword(value: ComponentValue | undefined): string | undefined {
  return value !== undefined && isTokenNode(value) && isTokenIdent(value.value)
    ? value.value[4].value.toLowerCase()
    : undefined;
}

/** Whether a value is a call of the function named. */
export function calls(value: ComponentValue | undefined, name: string): value is FunctionNode {
  return value !== undefined && isFunctionNode(value) && value.getName().toLowerCase() === name;
}

/**
 * Returns each colour among values, nested ones too, but not a colour's parts: what the colour
 * parser reads as one, and each call of a colour function of `COLOUR_FUNCTIONS`, which it may not
 * resolve.
 */
export function colours(values: readonly ComponentValue[]): ComponentValue[] {
  return values.flatMap((value) => {
    const call = isFunctionNode(value) && COLOUR_FUNCTIONS.has(value.getName().toLowerCase());
    if (color(value) === false && !call) {
      return colours(inside(value));
    }
    return keyword(value) === "transparent" ? [] : [value];
  });
}

/** Returns each `var()` among values, nested ones too. */
export function reads(values: readonly ComponentValue[]): FunctionNode[] {
  return values.flatMap((value) => [
    ...(calls(value, "var") ? [value] : []),
    ...reads(inside(value)),
  ]);
}

/** Returns the custom property that a `var()` reads, as it is written, or nothing. */
export function nameOf(call: FunctionNode): string {
  return significant(call.value)[0]?.toString() ?? "";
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
export function outside(values: readonly ComponentValue[]): string[] {
  return addresses(values).filter((address) => !address.startsWith("#"));
}

/**
 * Returns the size and the face of a `font`. The size stands before `/`, or else it is the last
 * value, but the last of all, that is a number, a length or a function, but one that a comma
 * follows, which is a face of a list. The face is all that follows the line height, or the size.
 */
export function fontOf(top: readonly ComponentValue[]): {
  size: ComponentValue[] | undefined;
  face: ComponentValue[];
} {
  const slash = top.findIndex((value) => value.toString() === "/");
  const sized = (value: ComponentValue, at: number): boolean =>
    at < top.length - 1 &&
    ((isTokenNode(value) && isTokenNumeric(value.value)) ||
      (isFunctionNode(value) && top[at + 1]?.toString() !== ","));
  const sizeAt = slash >= 0 ? slash - 1 : top.findLastIndex((value, at) => sized(value, at));
  const size = top[sizeAt];
  return { size: size && [size], face: top.slice(slash >= 0 ? slash + 2 : sizeAt + 1) };
}

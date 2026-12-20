// SPDX-License-Identifier: Apache-2.0
// The contrast of the pairs that `ui/design-system/foundations/contrast.json` lists, in both
// themes: a text holds 4.5 : 1 beside what it stands on, and a mark that a person needs 3 : 1.
//
// The bars are WCAG's: 1.4.3 for text, with no allowance for large text, and 1.4.11 for a mark.
// A mark whose need is 0 is decoration, listed so that a reader sees it was weighed. `pairs` reads
// the file, and refuses it where it is not JSON, and each entry that lacks a colour or names one
// that the table lacks; it checks nothing else.
import { list, record, text } from "./json.ts";
import { resolve, type Table, type Theme, THEMES } from "./table.ts";

/** The bar that every text pair holds. */
export const TEXT_BAR = 4.5;

/** A pair of colours, the contrast that it needs, and what it draws. */
export interface Pair {
  readonly front: string;
  readonly beside: string;
  readonly need: number;
  readonly draws: string;
}

/** A pair's contrast in a theme, where both of its colours are in the table. */
export interface Measured {
  readonly pair: Pair;
  readonly theme: Theme;
  readonly ratio: number;
}

/** Returns a colour's relative luminance, from its hex value. */
export function luminance(hex: string): number {
  const channels = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);
  const [r = 0, g = 0, b = 0] = channels.map((c) =>
    c <= 0.040_45 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Returns the contrast ratio of two hex colours, the lighter's over the darker's. */
export function ratio(one: string, other: string): number {
  const [light, dark] = [luminance(one), luminance(other)].toSorted((a, b) => b - a);
  return ((light ?? 0) + 0.05) / ((dark ?? 0) + 0.05);
}

/** The pairs of `contrast.json`, or each reason why it is refused. */
export type Listed =
  | { readonly kind: "taken"; readonly pairs: readonly Pair[] }
  | { readonly kind: "refused"; readonly faults: readonly string[] };

/** Returns the pairs of a list of `contrast.json`, and adds a fault for each entry it refuses. */
function listed(table: Table, field: "text" | "marks", entries: unknown, faults: string[]): Pair[] {
  const key = field === "text" ? "text" : "mark";
  return (list(entries) ?? []).flatMap((entry, at) => {
    const pair = record(entry);
    const front = text(pair?.[key]);
    const beside = text(pair?.["beside"]);
    const need = pair?.["need"];
    const draws = text(pair?.["draws"]) ?? "text";
    const where = `\`contrast.json\`: \`${field}[${at}]\``;
    if (front === undefined || beside === undefined) {
      faults.push(`${where} lacks its \`${key}\` or its \`beside\``);
      return [];
    }
    const unknown = [front, beside].filter(
      (name) => !table.colours.some((colour) => colour.name === name),
    );
    faults.push(
      ...unknown.map((name) => `${where} names \`${name}\`, which is no colour of the table`),
    );
    return [{ front, beside, need: typeof need === "number" ? need : TEXT_BAR, draws }];
  });
}

/** Reads `contrast.json`: its text pairs at the text bar, then its marks, or each reason why not. */
export function pairs(source: string, table: Table): Listed {
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch {
    return { kind: "refused", faults: ["`contrast.json` is not JSON"] };
  }
  const fields = record(parsed);
  const faults: string[] = [];
  const held = [
    ...listed(table, "text", fields?.["text"], faults),
    ...listed(table, "marks", fields?.["marks"], faults),
  ];
  return faults.length > 0 ? { kind: "refused", faults } : { kind: "taken", pairs: held };
}

/** Returns each pair's contrast in each theme, light first. */
export function measure(table: Table, measured: readonly Pair[]): Measured[] {
  return THEMES.flatMap((theme) =>
    measured.map((pair) => {
      const front = resolve(table.colours, pair.front, theme) ?? "#000000";
      const beside = resolve(table.colours, pair.beside, theme) ?? "#000000";
      return { pair, theme, ratio: ratio(front, beside) };
    }),
  );
}

/** Returns a line for each pair below its bar, in each theme. */
export function failures(table: Table, held: readonly Pair[]): string[] {
  return measure(table, held)
    .filter(({ pair, ratio: measured }) => measured < pair.need)
    .map(
      ({ pair, theme, ratio: measured }) =>
        `${theme}: ${pair.front} beside ${pair.beside} is ${measured.toFixed(2)} : 1, under ${pair.need}`,
    );
}

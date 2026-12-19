// SPDX-License-Identifier: Apache-2.0
// The contrast of the pairs that `ui/design-system/foundations/contrast.json` lists, in both
// themes: a text holds 4.5 : 1 beside what it stands on, and a mark that a person needs 3 : 1.
//
// The bars are WCAG's: 1.4.3 for text, with no allowance for large text, and 1.4.11 for a mark.
// A mark whose need is 0 is decoration, listed so that a reader sees it was weighed.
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

/** Returns the pairs of a list of `contrast.json`, whose colour in front is named by `key`. */
function listed(key: "text" | "mark", entries: unknown): Pair[] {
  return (list(entries) ?? []).flatMap((entry) => {
    const pair = record(entry);
    const front = text(pair?.[key]);
    const beside = text(pair?.["beside"]);
    const need = pair?.["need"];
    const draws = text(pair?.["draws"]) ?? "text";
    return front === undefined || beside === undefined
      ? []
      : [{ front, beside, need: typeof need === "number" ? need : TEXT_BAR, draws }];
  });
}

/** Returns the pairs of `contrast.json`: its text pairs at the text bar, then its marks. */
export function pairs(source: string): Pair[] {
  const fields = record(JSON.parse(source));
  return [...listed("text", fields?.["text"]), ...listed("mark", fields?.["marks"])];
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

/** Returns a line for each pair below its bar, or naming a colour that the table lacks. */
export function failures(table: Table, held: readonly Pair[]): string[] {
  const unknown = held
    .flatMap(({ front, beside }) => [front, beside])
    .filter((name) => !table.colours.some((colour) => colour.name === name))
    .map((name) => `contrast.json names \`${name}\`, which is no colour of the table`);
  const below = measure(table, held)
    .filter(({ pair, ratio: measured }) => measured < pair.need)
    .map(
      ({ pair, theme, ratio: measured }) =>
        `${theme}: ${pair.front} beside ${pair.beside} is ${measured.toFixed(2)} : 1, under ${pair.need}`,
    );
  return [...unknown, ...below];
}

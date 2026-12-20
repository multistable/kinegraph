// SPDX-License-Identifier: Apache-2.0
// The small table of design tokens, which the artifact takes whole, and what changes it: the
// tests of the table and of its schema plant their faults in it.
import { read, type Table } from "../../src/table.ts";

/** The themes of the small table. */
export const THEMED = [{ id: "light" }, { id: "dark" }];

/** Returns a family of plain design tokens, from each name and value. */
export function family(...entries: [string, unknown][]): unknown {
  return { tokens: entries.map(([name, value]) => ({ name, value, usage: "Raw. A value." })) };
}

/** Returns the family `color`, with each colour given by its name, value and usage. */
export function palette(...entries: [string, unknown, string][]): Record<string, unknown> {
  const tokens = entries.map(([name, value, usage]) => ({ name, value, usage }));
  return { color: { themes: THEMED, tokens } };
}

/** The colours of the small table: two raw, a meaning and two components, one of a raw colour. */
const COLOURS = palette(
  ["white", "#ffffff", "Raw. White."],
  ["black", "#000000", "Raw. Black."],
  ["ink", { light: "{black}", dark: "{white}" }, "Meaning. Text."],
  ["lamp", "{ink}", "Component. A lamp."],
  ["hatch", "{black}", "Component. A hatch, where no meaning fits."],
);

/** The `type` family of the small table: one font, three faces and one style. */
export const TYPE = {
  fonts: [{ family: "Face", file: "fonts/Face.ttf", weight: "400", style: "normal" }],
  families: { display: "Face, sans-serif", text: "system-ui", mono: "monospace" },
  groups: [
    {
      family: "text",
      styles: [
        { name: "body", fontSize: "14px", lineHeight: 1.4, fontWeight: 400, usage: "Text." },
      ],
    },
  ],
};

/** Returns a small table that the artifact takes whole, with the families given added or changed. */
export function small(changed: Record<string, unknown> = {}): string {
  return JSON.stringify({
    name: "small",
    version: 1,
    ...COLOURS,
    type: TYPE,
    spacing: family(["space-4", "4px"]),
    duration: family(["motion-reduced", "0ms"]),
    ...changed,
  });
}

/** Returns the table of a source that is taken, and throws where it is refused, saying why. */
export function tableOf(source: string): Table {
  const taken = read(source);
  if (taken.kind === "refused") {
    throw new Error(`the table is refused: ${taken.faults.join("; ")}`);
  }
  return taken.table;
}

/** Returns the faults of a table that is refused, and none of one that is taken. */
export function faults(source: string): readonly string[] {
  const taken = read(source);
  return taken.kind === "refused" ? taken.faults : [];
}

/** Returns the `type` family with its one style changed, or with a second style given. */
export function styled(
  style: Record<string, unknown>,
  second?: Record<string, unknown>,
): Record<string, unknown> {
  const [group] = TYPE.groups;
  const first = { ...group?.styles[0], ...style };
  return {
    type: {
      ...TYPE,
      groups: [{ ...group, styles: second === undefined ? [first] : [first, second] }],
    },
  };
}

/** Returns the small table's `type`, with its fonts, its faces or its groups changed. */
export function typed(changed: Record<string, unknown>): Record<string, unknown> {
  return { type: { ...TYPE, ...changed } };
}

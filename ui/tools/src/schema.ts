// SPDX-License-Identifier: Apache-2.0
// The schema of the table of design tokens, `ui/design-system/foundations/tokens.json`, in the
// Design System artifact's own shape: every object closed, every field typed, and every text that
// the canvas's stylesheet writes held to what CSS carries at its place, with no `;`, brace, quote,
// backslash or line break. A field that the schema refuses is said at its path, with what was
// expected there.
//
// What the schema cannot hold, since it is between fields, `table.ts` holds: what an alias names,
// the order of the colours' layers, a name given twice, a style's face, and the counts.
import { z } from "zod";

/** The name of a design token or a face, which a custom property takes, or a style's, a class's. */
const NAME = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/u;
/** A colour's value: hex, or an alias of another colour, `{name}`. */
const COLOUR = /^(?:#[0-9a-f]{6}|\{[A-Za-z0-9][A-Za-z0-9_-]{0,63}\})$/u;
/** One plain CSS value: no `var()` or `url()`, and none of what ends a declaration or a block. */
const PLAIN = /^(?!.*\b(?:var|url)\()[A-Za-z0-9 #%(),./+_-]{1,200}$/u;
/** A font's family, which the stylesheet writes inside quotes. */
const FAMILY = /^[A-Za-z0-9][A-Za-z0-9 _-]{0,63}$/u;
/** A name in a font stack: in quotes, or bare words. */
const STACKED = String.raw`(?:'[A-Za-z0-9][A-Za-z0-9 _-]*'|[A-Za-z][A-Za-z0-9-]*(?: [A-Za-z][A-Za-z0-9-]*)*)`;
/** A font stack: its names one after another, each after a comma. */
const STACK = new RegExp(`^${STACKED}(?:, ${STACKED})*$`, "u");
/** A font's file, beside the stylesheet, which writes it as TrueType. */
const FILE = /^fonts\/[A-Za-z0-9][A-Za-z0-9_.-]*\.ttf$/u;
/** A font's weight from 1 to 1000, or a variable font's range of two. */
const WEIGHT = /^(?:1000|[1-9][0-9]{0,2})(?: (?:1000|[1-9][0-9]{0,2}))?$/u;
/** A size of type in px, and a letter spacing in em or px. */
const SIZE = /^[0-9]+(?:\.[0-9]+)?px$/u;
const SPACING = /^-?(?:[0-9]+|[0-9]*\.[0-9]+)(?:em|px)$/u;
/** The floor of a size of type, in px, as DS-TYPE-001 sets it. */
const TYPE_FLOOR = 11;

const NAMED = "a name of up to 64 letters, digits, `-` and `_`, which a custom property takes";
const SIZED = `a size in px, of ${TYPE_FLOOR}px or more`;

/** Returns a text held to a pattern, which says what it expects where it is refused. */
function held(pattern: RegExp, expected: string): z.ZodString {
  return z.string({ error: expected }).regex(pattern, { error: expected });
}

/** Returns a value that is one text for both themes, or one for each. */
function themed(one: z.ZodString, expected: string) {
  return z.union([one, z.strictObject({ light: one, dark: one })], {
    error: `${expected}, or one for each theme: \`{"light": …, "dark": …}\``,
  });
}

/** Returns a theme of the colours, by its id. */
function theme(id: "light" | "dark") {
  return z.strictObject({
    id: z.literal(id, { error: `the id \`${id}\`` }),
    name: z.string({ error: "a text" }).optional(),
  });
}

const USAGE = z.string({ error: "a text that says what the design token is for" });
const COLOUR_TEXT = held(COLOUR, "a hex colour, `#rrggbb`, or an alias of a colour, `{name}`");
const PLAIN_TEXT = held(
  PLAIN,
  "one plain CSS value of up to 200 characters, with no `var()` or `url()`",
);

/** A colour: its value in each theme, and its usage, which opens with its layer. */
const COLOUR_TOKEN = z.strictObject({
  name: held(NAME, NAMED),
  value: themed(COLOUR_TEXT, "a hex colour, `#rrggbb`, or an alias of a colour, `{name}`"),
  usage: held(
    /^(?:raw|meaning|component)\./iu,
    "a usage that opens with its layer: `Raw.`, `Meaning.` or `Component.`",
  ),
});

/** A shadow, whose value may differ by theme. */
const SHADOW_TOKEN = z.strictObject({
  name: held(NAME, NAMED),
  value: themed(PLAIN_TEXT, "one plain CSS value"),
  usage: USAGE,
});

/** A design token of a plain family, such as a length or a duration: one value for both themes. */
const PLAIN_TOKEN = z.strictObject({ name: held(NAME, NAMED), value: PLAIN_TEXT, usage: USAGE });

/** Returns a family: a list of its design tokens under `tokens`. */
function family<Entry extends z.ZodType>(entry: Entry) {
  return z.strictObject(
    { tokens: z.array(entry, { error: "a list of design tokens" }) },
    { error: 'a family: `{"tokens": [...]}`' },
  );
}

/** A font file, and the face and weight that it serves. */
const FONT = z.strictObject({
  family: held(FAMILY, "a font's family, of letters, digits, spaces, `-` and `_`"),
  file: held(FILE, "a font's file, `fonts/<name>.ttf`"),
  weight: held(WEIGHT, "a weight from 1 to 1000, or a range of two such as `100 900`"),
  style: z.enum(["normal", "italic"], { error: "`normal` or `italic`" }),
});

const FACE = held(NAME, "the name of a face, which a custom property takes");

/** A type style. The face is its group's where it names none of its own. */
const STYLE = z.strictObject({
  name: held(NAME, "a name of up to 64 letters, digits, `-` and `_`, which a class takes"),
  family: FACE.optional(),
  fontSize: z
    .string({ error: SIZED })
    .refine((size) => SIZE.test(size) && Number(size.slice(0, -2)) >= TYPE_FLOOR, { error: SIZED }),
  lineHeight: z.number({ error: "a number above 0" }).gt(0, { error: "a number above 0" }),
  fontWeight: z
    .number({ error: "a weight from 1 to 1000" })
    .min(1, { error: "a weight from 1 to 1000" })
    .max(1000, { error: "a weight from 1 to 1000" }),
  letterSpacing: held(SPACING, "a letter spacing in em or px").optional(),
  usage: z.string({ error: "a text that says what the style is for" }),
});

/** A group of type styles in one face. */
const GROUP = z.strictObject({
  name: z.string({ error: "a text" }).optional(),
  family: FACE,
  styles: z.array(STYLE, { error: "a list of type styles" }),
});

/** The table of design tokens: every family besides `color`, `type` and `shadow` is plain. */
export const TABLE = z
  .object(
    {
      name: z.string({ error: "a text" }),
      version: z.number({ error: "a number" }),
      meta: z
        .record(z.string(), z.string({ error: "a text" }), { error: "a map of texts" })
        .optional(),
      color: z.strictObject(
        {
          themes: z.tuple([theme("light"), theme("dark")], {
            error: "the themes, light then dark",
          }),
          tokens: z.array(COLOUR_TOKEN, { error: "a list of colours" }),
        },
        { error: 'the colours: `{"themes": [...], "tokens": [...]}`' },
      ),
      type: z.strictObject(
        {
          fonts: z.array(FONT, { error: "a list of fonts" }),
          families: z.record(
            FACE,
            held(STACK, "a font stack: names in quotes or bare, after commas"),
            {
              error: "a map of each face to its font stack",
            },
          ),
          groups: z.array(GROUP, { error: "a list of groups of type styles" }),
        },
        { error: 'the type: `{"fonts": [...], "families": {...}, "groups": [...]}`' },
      ),
      shadow: family(SHADOW_TOKEN).optional(),
    },
    { error: "a map of families of design tokens" },
  )
  .catchall(family(PLAIN_TOKEN));

/** The table as the schema takes it. */
export type Taken = z.infer<typeof TABLE>;

/** A design token: its name, its value, one for both themes or one for each, and its usage. */
export type DesignToken = z.infer<typeof COLOUR_TOKEN>;

/** A font file, and the face that it serves. */
export type Font = z.infer<typeof FONT>;

/** Returns a field that the schema refuses as a person reads it: its path, and what was expected. */
export function said(issue: z.core.$ZodIssue): string {
  const path = issue.path.reduce<string>(
    (at, key) =>
      typeof key === "number" ? `${at}[${key}]` : `${at}${at === "" ? "" : "."}${String(key)}`,
    "",
  );
  const expected =
    issue.code === "unrecognized_keys"
      ? `takes no field ${issue.keys.map((key) => `\`${key}\``).join(", ")}`
      : issue.code === "invalid_key"
        ? (issue.issues[0]?.message ?? issue.message)
        : issue.message;
  return `\`${path === "" ? "tokens.json" : path}\`: ${expected}`;
}

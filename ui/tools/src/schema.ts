// SPDX-License-Identifier: Apache-2.0
// The schema of the table of design tokens, `ui/design-system/foundations/tokens.json`, in the
// Design System artifact's own shape: every object closed, every key and field typed, and every
// text that the canvas's stylesheet writes built from a closed grammar of what CSS carries at its
// place. Nothing outside the grammar is admitted, so no text holds a `;`, a brace, a backslash, a
// line break, a bracket left open, or a quote but around a family in a font stack, and none calls
// a function that the grammar does not name. A field that the schema refuses is said at its path,
// with what was expected there.
//
// Each pattern is written here once. What the schema cannot hold, since it is between fields,
// `table.ts` holds: what an alias names, the order of the colours' layers, a name given twice, a
// style's face, and the counts.
import { z } from "zod";

import { record } from "./json.ts";

/** Returns a pattern that a whole text matches, by any one of the sources given. */
function whole(...sources: readonly string[]): RegExp {
  return new RegExp(`^(?:${sources.join("|")})$`, "u");
}

/** What follows a name's first character: up to 63 letters, digits, `-` and `_`. */
const NAME_REST = "[A-Za-z0-9_-]{0,63}";
/** A name of a design token or a face, which a custom property takes, or of a style, a class's. */
const NAME_SOURCE = `[A-Za-z0-9]${NAME_REST}`;
/** A hex colour, in lower case. */
const HEX_SOURCE = "#[0-9a-f]{6}";
/** An alias of a colour, `{name}`, which holds the name it aliases. */
const ALIAS_SOURCE = String.raw`\{(${NAME_SOURCE})\}`;
/** A number at or above 0, with a fraction or none. */
const UNSIGNED = String.raw`(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)`;
/** A number, with a sign where it is below 0. */
const NUMBER = `-?${UNSIGNED}`;
/** A length of a shadow: in px, or 0 as CSS writes it bare. */
const LENGTH = `(?:${NUMBER}px|0)`;
/** A shadow's blur, which is never below 0. */
const BLUR = `(?:${UNSIGNED}px|0)`;
/** The keywords that every property takes, which a custom property would take for itself. */
const CSS_WIDE = "initial|inherit|unset|revert|revert-layer";
/** A keyword, such as `linear`: lower-case words, joined by `-`, and none of the CSS-wide ones. */
const KEYWORD = `(?!(?:${CSS_WIDE})(?![a-z-]))[a-z]+(?:-[a-z]+)*`;
/** A number from 0 to 1, as a curve's first and third are: a browser refuses any other. */
const ZERO_TO_ONE = String.raw`(?:0(?:\.[0-9]+)?|\.[0-9]+|1(?:\.0+)?)`;
/** An easing curve: `cubic-bezier` of four numbers, the first and third from 0 to 1. */
const CURVE = String.raw`cubic-bezier\(${ZERO_TO_ONE}, ${NUMBER}, ${ZERO_TO_ONE}, ${NUMBER}\)`;
/** A font's family, which the stylesheet writes inside quotes. */
const FAMILY_SOURCE = "[A-Za-z0-9][A-Za-z0-9 _-]{0,63}";
/** A bare word of a font's name: in any case, none of the CSS-wide keywords, nor `default`. */
const WORD = `(?!(?i:${CSS_WIDE}|default)(?![A-Za-z0-9-]))[A-Za-z][A-Za-z0-9-]*`;
/**
 * A name in a font stack: a family in quotes, or a bare name of one word. A bare name of more is
 * not taken, since a browser refuses one that opens with a generic family, such as `Serif Gothic`.
 */
const STACKED = `(?:'${FAMILY_SOURCE}'|${WORD})`;
/** A font's weight, from 1 to 1000. */
const ONE_WEIGHT = "(?:1000|[1-9][0-9]{0,2})";

/** A name of a design token, a face or a style. */
const NAME = whole(NAME_SOURCE);
/** A colour's hex value. */
export const HEX = whole(HEX_SOURCE);
/** A colour's alias of another, whose first group is the name it aliases. */
export const ALIAS = whole(ALIAS_SOURCE);
/** A colour's value: hex, or an alias of another colour. */
const COLOUR = whole(HEX_SOURCE, ALIAS_SOURCE);
/** The name of a family of design tokens, or of a field of `meta`. */
const KEY = whole(`[a-z]${NAME_REST}`);
/**
 * One plain CSS value, of up to 200 characters: a number, bare or in px or ms, a keyword, or an
 * easing curve.
 */
const PLAIN = new RegExp(
  String.raw`^(?=.{1,200}$)(?:${NUMBER}(?:px|ms)?|${KEYWORD}|${CURVE})$`,
  "u",
);
/** A shadow: its two offsets, then its blur and its spread where it has them, then a hex colour. */
const SHADOW = whole(`${LENGTH} ${LENGTH}(?: ${BLUR}(?: ${LENGTH})?)? ${HEX_SOURCE}`);
/** A font's family. */
const FAMILY = whole(FAMILY_SOURCE);
/** A font stack: its names one after another, each after a comma and a space. */
const STACK = whole(`${STACKED}(?:, ${STACKED})*`);
/** A font's file, beside the stylesheet, which writes it as TrueType. */
const FILE = /^fonts\/[A-Za-z0-9][A-Za-z0-9_.-]*\.ttf$/u;
/** A font's weight, or a variable font's range of two. */
const WEIGHT = whole(`${ONE_WEIGHT}(?: ${ONE_WEIGHT})?`);
/** A size of type in px, whose first group is the number. */
const SIZE = new RegExp(`^(${UNSIGNED})px$`, "u");
/** A letter spacing, in em or px. */
const SPACING = whole(`${NUMBER}(?:em|px)`);
/** The floor of a size of type, in px, as DS-TYPE-001 sets it. */
const TYPE_FLOOR = 11;

const NAMED = "a name of up to 64 letters, digits, `-` and `_`, which a custom property takes";
const SIZED = `a size in px, of ${TYPE_FLOOR}px or more`;
const WEIGHED = "a weight from 1 to 1000";
const COLOURED = "a hex colour in lower case, `#rrggbb`, or an alias of a colour, `{name}`";
const KEYED =
  "a name of up to 64 letters, digits, `-` and `_`, which opens with a letter in lower case";

/** Returns a text held to a pattern, which says what it expects where it is refused. */
function held(pattern: RegExp, expected: string): z.ZodString {
  return z.string({ error: expected }).regex(pattern, { error: expected });
}

/**
 * Returns a map whose every key is held to a pattern, read beside the map itself, so that a key
 * and the map's fields are each said: zod's maps pass over a key `__proto__` without a word, and
 * the table would lose what it holds. The keys add nothing to what the map reads.
 */
function keyed<Held extends z.ZodType>(key: RegExp, expected: string, map: Held) {
  const keys = z.unknown().check((payload) => {
    for (const name of Object.keys(record(payload.value) ?? {})) {
      if (!key.test(name)) {
        payload.issues.push({ code: "custom", message: expected, input: name, path: [name] });
      }
    }
  });
  return z.intersection(
    keys.transform(() => ({})),
    map,
  );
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
const PLAIN_TEXT = held(
  PLAIN,
  "one plain CSS value of up to 200 characters: a number, bare or in px or ms, a keyword in " +
    "lower case that is none of the CSS-wide ones, or `cubic-bezier` of four numbers, the first " +
    "and third from 0 to 1",
);
const SHADOWED =
  "a shadow: two offsets in px, a blur of 0 or more and a spread where it has them, then a hex " +
  "colour in lower case";

/** A colour: its value in each theme, and its usage, which opens with its layer. */
const COLOUR_TOKEN = z.strictObject({
  name: held(NAME, NAMED),
  value: themed(held(COLOUR, COLOURED), COLOURED),
  usage: held(
    /^(?:raw|meaning|component)\./iu,
    "a usage that opens with its layer: `Raw.`, `Meaning.` or `Component.`",
  ),
});

/** A shadow, whose value may differ by theme. */
const SHADOW_TOKEN = z.strictObject({
  name: held(NAME, NAMED),
  value: themed(held(SHADOW, SHADOWED), SHADOWED),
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
  weight: held(WEIGHT, `${WEIGHED}, or a range of two such as \`100 900\``),
  style: z.enum(["normal", "italic"], { error: "`normal` or `italic`" }),
});

const FACE = held(NAME, "the name of a face, which a custom property takes");

/** A type style. The face is its group's where it names none of its own. */
const STYLE = z.strictObject({
  name: held(NAME, "a name of up to 64 letters, digits, `-` and `_`, which a class takes"),
  family: FACE.optional(),
  fontSize: z
    .string({ error: SIZED })
    .refine((size) => Number(SIZE.exec(size)?.[1]) >= TYPE_FLOOR, { error: SIZED }),
  lineHeight: z.number({ error: "a number above 0" }).gt(0, { error: "a number above 0" }),
  fontWeight: z.number({ error: WEIGHED }).min(1, { error: WEIGHED }).max(1000, { error: WEIGHED }),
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
export const TABLE = keyed(
  KEY,
  KEYED,
  z
    .object(
      {
        name: z.string({ error: "a text" }),
        version: z.number({ error: "a number" }),
        meta: keyed(
          KEY,
          KEYED,
          z.record(z.string(), z.string({ error: "a text" }), { error: "a map of texts" }),
        ).optional(),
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
            families: keyed(
              NAME,
              "the name of a face, which a custom property takes",
              z.record(
                z.string(),
                held(
                  STACK,
                  "a font stack: names after a comma and a space each, in quotes, or bare of " +
                    "one word that is no CSS-wide keyword nor `default`",
                ),
                { error: "a map of each face to its font stack" },
              ),
            ),
            groups: z.array(GROUP, { error: "a list of groups of type styles" }),
          },
          { error: 'the type: `{"fonts": [...], "families": {...}, "groups": [...]}`' },
        ),
        shadow: family(SHADOW_TOKEN).optional(),
      },
      { error: "a map of families of design tokens" },
    )
    .catchall(family(PLAIN_TOKEN)),
);

/** The table as the schema takes it. */
export type Taken = z.infer<typeof TABLE>;

/** A design token: its name, its value, one for both themes or one for each, and its usage. */
export type DesignToken = z.infer<typeof COLOUR_TOKEN>;

/** A font file, and the face that it serves. */
export type Font = z.infer<typeof FONT>;

/** Returns a key of a path as it is read: after a dot, or in brackets where it holds another character. */
function step(key: PropertyKey): string {
  if (typeof key === "number") {
    return `[${key}]`;
  }
  const name = String(key);
  return /^[A-Za-z0-9_-]+$/u.test(name) ? `.${name}` : `[${JSON.stringify(name)}]`;
}

/** Returns a field that the schema refuses as a person reads it: its path, and what was expected. */
export function said(issue: z.core.$ZodIssue): string {
  const path = issue.path
    .map((key) => step(key))
    .join("")
    .replace(/^\./u, "");
  const expected =
    issue.code === "unrecognized_keys"
      ? `takes no field ${issue.keys.map((key) => `\`${key}\``).join(", ")}`
      : issue.message;
  return `\`${path === "" ? "tokens.json" : path}\`: ${expected}`;
}

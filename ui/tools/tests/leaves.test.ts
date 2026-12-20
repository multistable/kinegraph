// SPDX-License-Identifier: Apache-2.0
// The leaves: how one is read, and each fault of a leaf or an ID that the checks find.
import { expect, test } from "vitest";

import { idFaults, leaf, leafFaults, type Repository } from "../src/leaves.ts";

const TESTS = "ui/tools/tests/colour.test.ts";
const PATH = "ui/design-system/foundations/colour.md";

/** Returns what the checks see of a small repository: test files, covered files and a leaf. */
function small(): Repository {
  const files = new Map([
    [
      TESTS,
      [
        'test("ink holds", () => {});',
        "// ink is dark",
        '// test("ink in a comment", () => {});',
        "const quoted = 'test(\"ink in a string\", () => {});';",
      ].join("\n"),
    ],
    ["f", 'test("x", () => {});'],
    ["a", ""],
    ["ui/design-system/foundations/tokens.json", "{}"],
    ["ui/design-system/foundations/contrast.json", "{}"],
    [PATH, ""],
    ["tools/xtask/rules/ink-floor.css.yml", "id: ink-floor.css"],
    ["tools/xtask/rules/closed-set.python.yml", "id: closed-set.python"],
    ["tools/xtask/rules/ink-pale.yml", "id: ink-pale"],
    ["tools/xtask/rules/ink-dim..yml", "id: ink-dim"],
    ["tools/xtask/rules/ink-old.css.yml.bak", "id: ink-old"],
    ["tools/xtask/rules/ink-note.css.md", "id: ink-note"],
  ]);
  return {
    exists: (path) => files.has(path),
    read: (path) => files.get(path),
    names: (folder) =>
      [...files.keys()]
        .filter((path) => path.startsWith(`${folder}/`))
        .map((path) => path.slice(folder.length + 1)),
  };
}

/** Returns a leaf's text, with the lines given in place of its covers and its design rules. */
function written(covers: string, rules: readonly string[]): string {
  return ["---", covers, "---", "", "# Colour", "", "Holds the colours.", "", ...rules, ""].join(
    "\n",
  );
}

/** Returns the faults of one leaf, each without the leaf's path. */
function faultsOf(source: string): string[] {
  return leafFaults([leaf(PATH, source)], small()).map((fault) => fault.replace(`${PATH}: `, ""));
}

const COVERS = [
  "covers:",
  "  - ui/design-system/foundations/tokens.json",
  "  - ui/design-system/foundations/contrast.json",
].join("\n");
const WHY = "**Why:** text is read.";
const RULE = [
  "### DS-COLOUR-001 Ink is dark",
  "",
  "Ink is the darkest colour.",
  WHY,
  `**Held by:** the test "ink holds" in \`${TESTS}\`.`,
];
const SECOND = [
  "### DS-COLOUR-002 Paper is light",
  "**Why:** text stands on it.",
  "**Held by:** a reader.",
];
const OPENS =
  "opens with no front matter: a line `---`, then `covers: []` or `covers:` and a line `  - <path>` for each path that it covers, then a line `---`";
const LACKS = "DS-COLOUR-001 lacks its **Why:** or its **Held by:** line";
const NO_TEST = 'DS-COLOUR-001 names no test, and does not say "a reader"';
const LINKED = (id: string): string =>
  `${id} writes \`](\` in its heading or its **Held by:** line, which the index copies as written`;

/** Returns a leaf of the lines given, at the limits: one covered path and a rule of one letter. */
function atLimits(lines: number): string {
  const filler = Array.from({ length: lines - 12 }, () => "-");
  return written("covers:\n  - a", [
    "### DS-A-001 x",
    ...filler,
    "**Why:** a.",
    '**Held by:** the test "x" in `f`.',
  ]);
}

/**
 * A leaf is read: what it covers, its size and each design rule with its reason and its holder.
 *
 * Scenario: a leaf with two covered files and two design rules is read; the second rule's reason
 * stands right under its heading, and the first holds a heading of the fourth level.
 *
 * Expected behavior:
 * - its covers and its line count are read, and a heading of the fourth level is no stray;
 * - each design rule's ID, area, title, reason and holder are read, and stop at the next heading;
 * - it has no fault.
 */
test("a leaf is read whole", () => {
  const read = leaf(PATH, written(COVERS, [...RULE, "#### An example", "", ...SECOND]));

  expect([read.covers, read.lines, read.strays]).toEqual([
    ["ui/design-system/foundations/tokens.json", "ui/design-system/foundations/contrast.json"],
    20,
    [],
  ]);
  expect(read.rules).toEqual([
    {
      id: "DS-COLOUR-001",
      area: "COLOUR",
      title: "Ink is dark",
      why: "text is read.",
      heldBy: `the test "ink holds" in \`${TESTS}\`.`,
    },
    {
      id: "DS-COLOUR-002",
      area: "COLOUR",
      title: "Paper is light",
      why: "text stands on it.",
      heldBy: "a reader.",
    },
  ]);
  expect(leafFaults([read], small())).toEqual([]);
});

/**
 * A fence of code holds no design rule: a heading or a field in it is an example, and is not read.
 * A fence opens at a line of up to three spaces, then three backticks or tildes or more, and
 * closes at a line of its own character alone, as long as its opening one or longer.
 *
 * Scenario: a leaf's first design rule holds, before its reason, a fence of four backticks with a
 * line of five tildes, an example rule's heading and reason and a line of three backticks; after it, a fence of three
 * tildes holds a heading of no rule; then lines that open no fence: two backticks, three backticks
 * at four spaces, and two tildes with three backticks inside the line. A second design rule follows;
 * then a fence at three spaces' indent holds a line of three backticks and a word and another
 * example, and closes at the same indent; a third design rule follows, and a last fence never
 * closes.
 *
 * Expected behavior:
 * - the three design rules are read, the first with its own reason;
 * - no heading in a fence is a design rule or a stray, and the leaf has no fault.
 */
test("a fence of code holds no design rule", () => {
  const example = [
    "### DS-COLOUR-009 An example",
    "**Why:** an example.",
    "**Held by:** a reader.",
  ];
  const third = [
    "### DS-COLOUR-003 Lines are thin",
    "**Why:** they part.",
    "**Held by:** a reader.",
  ];
  const read = leaf(
    PATH,
    written(COVERS, [
      ...RULE.slice(0, 3),
      "````md",
      "~~~~~",
      "### DS-COLOUR-008 An example",
      "```",
      ...example,
      "````",
      ...RULE.slice(3),
      "~~~",
      "### Notes",
      "~~~",
      "``two`` backticks open no fence,",
      "    ```",
      "~~two~~ tildes open none, nor do ``` inside a line.",
      ...SECOND,
      "   ```",
      "```text",
      ...example,
      "   ```",
      ...third,
      "```",
      "### DS-COLOUR-010 Never closed",
    ]),
  );

  expect(read.rules.map(({ id, why }) => [id, why])).toEqual([
    ["DS-COLOUR-001", "text is read."],
    ["DS-COLOUR-002", "text stands on it."],
    ["DS-COLOUR-003", "they part."],
  ]);
  expect([read.strays, leafFaults([read], small())]).toEqual([[], []]);
});

/**
 * A leaf at each limit is read, and has no fault.
 *
 * Scenario: a leaf of 80 lines covers a path of one character, and holds one design rule whose
 * area and title are each of one letter, held by a test of a one-letter title in a file of a
 * one-letter name.
 *
 * Expected behavior:
 * - its 80 lines, its covered path and its design rule are read;
 * - it has no fault.
 */
test("a leaf at its limits is read", () => {
  const read = leaf(PATH, atLimits(80));

  expect([
    read.lines,
    read.covers,
    read.rules.map(({ id, area, title }) => [id, area, title]),
  ]).toEqual([80, ["a"], [["DS-A-001", "A", "x"]]]);
  expect(leafFaults([read], small())).toEqual([]);
});

/**
 * A lint that is a rule of ast-grep, in any language, holds a design rule, and a lint to come needs
 * none yet.
 *
 * Scenario: one design rule is held by the lint `ink-floor`, whose rule is of CSS; another by the
 * lint `closed-set`, whose rule is of Python; a third by a reader, until the lint `ink-ceiling`,
 * which has none. Then a design rule is held by the lint `ink-pale`, whose file names no language,
 * by `ink-dim`, whose file names an empty one, by `ink-old`, whose file has a part more, and by
 * `ink-note`, whose file is no `.yml`.
 *
 * Expected behavior:
 * - the leaf has no fault;
 * - none of the four is a rule.
 */
test("a lint that is a rule holds a design rule", () => {
  const held = [...RULE.slice(0, 4), "**Held by:** the lint `ink-floor`."];
  const other = [
    "### DS-COLOUR-003 Ink is closed",
    "**Why:** one set.",
    "**Held by:** the lint `closed-set`.",
  ];
  const coming = [
    "### DS-COLOUR-002 Ink is one",
    "**Why:** one ink.",
    "**Held by:** a reader, until the lint `ink-ceiling`.",
  ];

  const read = leaf(PATH, written(COVERS, [...held, ...other, ...coming]));
  const named = (word: string): string[] =>
    faultsOf(written(COVERS, [...RULE.slice(0, 4), `**Held by:** the lint \`${word}\`.`]));
  const none = ["ink-pale", "ink-dim", "ink-old", "ink-note"];

  expect(leafFaults([read], small())).toEqual([]);
  expect(none.map((word) => named(word))).toEqual(
    none.map((word) => [`DS-COLOUR-001 names the lint \`${word}\`, which no rule is`]),
  );
});

/**
 * Each fault of a leaf is found: its size, its covers, its headings, its IDs, what holds its design
 * rules, and a `](` where the index copies the text as it is written.
 *
 * Scenario: the leaf is planted with one fault at a time, and once with a link in one design rule's
 * heading and another in the next one's holder; then a second leaf holds the first's ID.
 *
 * Expected behavior:
 * - each planted leaf has exactly the faults that name what is wrong;
 * - a lint named as a holder must be a rule; one named after "until" is one to come;
 * - the second leaf's ID is another design rule's, across the two leaves.
 */
test("a planted leaf fault is found", () => {
  const leafWith = (rules: readonly string[]): string => written(COVERS, rules);
  const heldBy = (holder: string): string[] => [...RULE.slice(0, 4), `**Held by:** ${holder}`];
  const stray = (heading: string): [string, string[]] => [
    leafWith([heading, ...RULE]),
    [`\`${heading}\` heads no design rule, as \`### DS-<AREA>-NNN <title>\``],
  ];
  const planted: [string, string[]][] = [
    [atLimits(81), ["81 lines, over the 80 that a leaf holds"]],
    [written("title: Colour", RULE), [OPENS]],
    [written("covers:", RULE), [OPENS]],
    [leafWith(RULE).replace("\n---\n\n# Colour", "\n\n# Colour"), [OPENS]],
    [written("covers:\n  - ", RULE), [OPENS]],
    [`x\n${leafWith(RULE)}`, [OPENS]],
    [
      written("covers:\n  - ui/design-system/foundations/gone.json", RULE),
      ["covers ui/design-system/foundations/gone.json, which does not exist"],
    ],
    [
      leafWith([...RULE, "### DS-TYPE-001 Text is B612", WHY, "**Held by:** a reader."]),
      ["holds design rules of more than one area"],
    ],
    [leafWith([...RULE, ...RULE]), ["DS-COLOUR-001 is another design rule's ID"]],
    [leafWith(RULE.filter((line) => line !== WHY)), [LACKS]],
    [leafWith(RULE.slice(0, 4)), [LACKS]],
    [leafWith([...RULE.filter((line) => line !== WHY), ...SECOND]), [LACKS]],
    [
      leafWith(heldBy(`the test "ink holds not" in \`${TESTS}\`.`)),
      [`DS-COLOUR-001 names "ink holds not", no test of ${TESTS}`],
    ],
    [
      leafWith(heldBy(`the test "ink is dark" in \`${TESTS}\`.`)),
      [`DS-COLOUR-001 names "ink is dark", no test of ${TESTS}`],
    ],
    [
      leafWith(heldBy(`the test "ink in a comment" in \`${TESTS}\`.`)),
      [`DS-COLOUR-001 names "ink in a comment", no test of ${TESTS}`],
    ],
    [
      leafWith(heldBy(`the test "ink in a string" in \`${TESTS}\`.`)),
      [`DS-COLOUR-001 names "ink in a string", no test of ${TESTS}`],
    ],
    [
      leafWith(heldBy('the test "ink holds" in `gone.test.ts`.')),
      ['DS-COLOUR-001 names "ink holds", no test of gone.test.ts'],
    ],
    [leafWith(heldBy("care.")), [NO_TEST]],
    [
      leafWith(heldBy("the lint `ink-dark`.")),
      ["DS-COLOUR-001 names the lint `ink-dark`, which no rule is"],
    ],
    [leafWith(heldBy("the lint `i`.")), ["DS-COLOUR-001 names the lint `i`, which no rule is"]],
    [leafWith(heldBy("the lint ``.")), [NO_TEST]],
    [leafWith(heldBy(`the test "" in \`${TESTS}\`.`)), [NO_TEST]],
    [leafWith(heldBy('the test "ink holds" in ``.')), [NO_TEST]],
    stray("### DS--001 Ink"),
    stray("### DS-colour-002 Ink"),
    stray("### DS-COLOUR-02 Ink"),
    stray("### DS-COLOUR-0002 Ink"),
    stray("### DS-COLOUR-002 "),
    stray("### Notes"),
    stray("### x ### DS-COLOUR-002 Ink"),
    [
      leafWith([
        "### DS-COLOUR-001 Ink, as [type](type.md) says",
        ...RULE.slice(1),
        ...SECOND.slice(0, 2),
        "**Held by:** a reader, as [scale](type.md#scale) says.",
      ]),
      [LINKED("DS-COLOUR-001"), LINKED("DS-COLOUR-002")],
    ],
  ];

  const found = planted.map(([source]) => faultsOf(source));
  const other = "ui/design-system/foundations/type.md";
  const twice = leafFaults([leaf(PATH, leafWith(RULE)), leaf(other, leafWith(RULE))], small());

  expect(found).toEqual(planted.map(([, faults]) => faults));
  expect(twice).toEqual([`${other}: DS-COLOUR-001 is another design rule's ID`]);
});

/**
 * An ID that no leaf holds is found, once, wherever a file names it; a text that is no ID is not.
 *
 * Scenario: a board names an ID that a leaf holds, twice one that none does, one of a one-letter
 * area, and texts that are no ID: inside a word, of four digits, of two, and of no area.
 *
 * Expected behavior:
 * - each unknown ID is found once, in its order;
 * - no text that is no ID is found.
 */
test("an ID that no leaf holds is found", () => {
  const board = [
    "<p>DS-COLOUR-001</p><p>DS-COLOUR-404</p><p>DS-COLOUR-404</p>",
    "<p>XDS-COLOUR-405 DS-COLOUR-4060 DS-COLOUR-40 DS--407</p><p>DS-A-408</p>",
  ].join("\n");

  expect(idFaults("board.dc.html", board, new Set(["DS-COLOUR-001"]))).toEqual([
    "board.dc.html: names DS-COLOUR-404, which no leaf holds",
    "board.dc.html: names DS-A-408, which no leaf holds",
  ]);
});

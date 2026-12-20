// SPDX-License-Identifier: Apache-2.0
// The leaves: how one is read, and each fault of a leaf, a link or an ID that the checks find.
import { expect, test } from "vitest";

import { idFaults, leaf, leafFaults, linkFaults, links, type Look } from "../src/leaves.ts";

const TESTS = "ui/tools/tests/colour.test.ts";
const PATH = "ui/design-system/foundations/colour.md";

/** Returns what the checks see of a small repository: test files, covered files and a leaf. */
function small(): Look {
  const files = new Map([
    [TESTS, 'test("ink holds", () => {});\n// ink is dark'],
    ["f", 'test("x", () => {});'],
    ["a", ""],
    ["ui/design-system/foundations/tokens.json", "{}"],
    ["ui/design-system/foundations/contrast.json", "{}"],
    ["ui/design-system/foundations/a(1).md", ""],
    [PATH, ""],
  ]);
  return { exists: (path) => files.has(path), read: (path) => files.get(path) };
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
  "opens with no `covers:`, as `covers: []` or as a line `  - <path>` for each path that it covers";
const LACKS = "DS-COLOUR-001 lacks its **Why:** or its **Held by:** line";
const NO_TEST = 'DS-COLOUR-001 names no test, and does not say "a reader"';
const LINKED = (id: string): string =>
  `${id} links from its heading or its **Held by:** line, which the index copies as written`;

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
 * Each fault of a leaf is found: its size, its covers, its headings, its IDs, what holds its design
 * rules, and a link where the index copies the text as it is written.
 *
 * Scenario: the leaf is planted with one fault at a time, and once with a link in one design rule's
 * heading and another in the next one's holder; then a second leaf holds the first's ID.
 *
 * Expected behavior:
 * - each planted leaf has exactly the faults that name what is wrong;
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
      leafWith(heldBy('the test "ink holds" in `gone.test.ts`.')),
      ['DS-COLOUR-001 names "ink holds", no test of gone.test.ts'],
    ],
    [leafWith(heldBy("care.")), [NO_TEST]],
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
 * A link that leads to no file of the repository is found, inline or in a reference definition; an
 * outside address, an anchor, a link that leads to a file, and a link in code are not.
 *
 * Scenario: a page in `ui/design-system/` links to files that exist, written in brackets, with a
 * title, with an anchor, and with parentheses in the name; to files that do not, one of a
 * one-character name and one whose name opens with `:`; to an anchor of its own; and to outside
 * addresses, one of a one-letter scheme. It defines references to a file that exists, and to two
 * that do not, one in angle brackets and one at an indent; holds links to missing files in a code
 * span, in one of two backticks, in one that holds spaces, and in a fence of code, on its opening
 * line and inside it, after a blank line too; and holds lone backticks, each parted from the next by
 * a blank line, empty or of spaces or of a tab, and a link to a missing file between each two. A
 * page with no link is read too, and where each target stands is read, after a code span and a
 * space, and none where a link has no target.
 *
 * Expected behavior:
 * - the eight links to missing files outside code alone are found, in their order, since a code
 *   span ends with its paragraph;
 * - the page with no link has no fault;
 * - each target is read where it stands.
 */
test("a link to no file is found", () => {
  const page = [
    "[tokens](foundations/tokens.json)",
    "[gone](foundations/gone.md#why)",
    "[here](#why)",
    "[WCAG](https://www.w3.org/TR/WCAG22/)",
    "([in brackets](foundations/tokens.json))",
    '[titled](foundations/tokens.json "the tokens")',
    "[anchored](foundations/tokens.json#color)",
    "",
    "[angled]: <foundations/gone-angled.md>",
    "",
    "[short](b)",
    "[colon](:gone)",
    "[one letter](a:b)",
    "[paired](foundations/a(1).md)",
    "In code: `[a](code.md)`, ``[b](code.md)``, `a [c](code.md) b`.",
    "A lone ` here.",
    "",
    "[lone](gone-lone.md), and ` there.",
    "  ",
    "[spaces](gone-spaces.md), and ` there.",
    "\t",
    "[tab](gone-tab.md), and ` there.",
    "",
    "[ref]: foundations/tokens.json",
    "  [gone ref]: foundations/gone-ref.md",
    "",
    "```[c](opening.md)",
    "[d](fenced.md)",
    "",
    "[e](fenced.md)",
    "```",
  ].join("\n");

  expect(linkFaults("ui/design-system/README.md", page, small())).toEqual([
    "ui/design-system/README.md: links to foundations/gone.md, which does not exist",
    "ui/design-system/README.md: links to foundations/gone-angled.md, which does not exist",
    "ui/design-system/README.md: links to b, which does not exist",
    "ui/design-system/README.md: links to :gone, which does not exist",
    "ui/design-system/README.md: links to gone-lone.md, which does not exist",
    "ui/design-system/README.md: links to gone-spaces.md, which does not exist",
    "ui/design-system/README.md: links to gone-tab.md, which does not exist",
    "ui/design-system/README.md: links to foundations/gone-ref.md, which does not exist",
  ]);
  expect(links("  [r]: <x.md>\n[s](y.md) `a` [t]( z.md ) [e]() [f](<>)")).toEqual([
    { at: 8, target: "x.md" },
    { at: 18, target: "y.md" },
    { at: 33, target: "z.md" },
  ]);
  expect(linkFaults("ui/design-system/README.md", "no link", small())).toEqual([]);
});

/**
 * A link's target is read where CommonMark reads one, and nowhere else.
 *
 * Scenario: a page links inline to missing files after a space, on the next line, in angle
 * brackets with a space in the name or of one character, with a pair of empty parentheses in the name, and with a colon
 * after its anchor; it defines references to missing files whose target follows on the next line,
 * after a tab or spaces on each side of the line break, whose label runs over two lines, whose
 * target holds angle brackets, and at three spaces. It also holds texts that CommonMark reads as
 * no link: an empty target, bare or in angle brackets; angle brackets that hold another or a line
 * break; a reference at four spaces or inside a line; labels of a space alone, opening or closing
 * with another bracket, or holding one; and a reference whose target follows a blank line.
 *
 * Expected behavior:
 * - each missing file of a link is found, in its order, named as its target names it;
 * - no text that is no link is read as one.
 */
test("a link's target is read where CommonMark reads one", () => {
  const page = [
    "[spaced]( gone-spaced.md )",
    "[broken](",
    "  gone-broken.md)",
    "[angled](<gone file.md>) [one](<g>)",
    "[paired](gone().md) [colon](gone-colon.md#part:one)",
    "[empty]() [empty angled](<>) [lt](<gone<lt.md>) [nl](<gone",
    "nl.md>)",
    "",
    "[next]:",
    "gone-next.md",
    "[tabbed]:\t",
    "\tgone-tabbed.md",
    "[spaced ref]: ",
    " gone-spaced-ref.md",
    "[two",
    "lines]: gone-label.md",
    "[sign]: gone<1>.md",
    "   [three]: gone-three.md",
    "    [four]: gone-four.md",
    "Text [mid]: gone-mid.md",
    "[ ]: gone-space-label.md",
    "[[b]: gone-bracket.md",
    "[]]: gone-close.md",
    "[a]b]: gone-after.md",
    "[a[b]: gone-open.md",
    "[blank]:",
    "",
    "gone-after-blank.md",
  ].join("\n");

  const missing = linkFaults("ui/design-system/README.md", page, small()).map((fault) =>
    fault.replace(
      /^ui\/design-system\/README\.md: links to ([\s\S]*), which does not exist$/u,
      "$1",
    ),
  );

  expect(missing).toEqual([
    "gone-spaced.md",
    "gone-broken.md",
    "gone file.md",
    "g",
    "gone().md",
    "gone-colon.md",
    "gone-next.md",
    "gone-tabbed.md",
    "gone-spaced-ref.md",
    "gone-label.md",
    "gone<1>.md",
    "gone-three.md",
  ]);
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

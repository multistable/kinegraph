// SPDX-License-Identifier: Apache-2.0
// Reads the leaves of the design system, and finds what is wrong with them.
//
// A leaf is a Markdown file under `foundations/`, `components/`, `patterns/`, `words/` or
// `canvases/` of `ui/design-system/`. It opens with the paths of the code that it covers
// (`covers:`), between two lines `---`, then its title, then its design rules: each
// `### DS-<AREA>-NNN <title>`, the rule, a `**Why:**` line and a `**Held by:**` line. What holds a
// design rule is a test, named as `the test "<title>" in \`<file>\`` and standing at the top level
// of its file, a lint of ast-grep, named as ``the lint `<word>` `` and written as a rule
// `<word>.<language>.yml` of `tools/xtask/rules/`, of any language, or "a reader". The laws: an ID
// is a design rule's alone, every `###` heading is a design rule's, every test and lint that a leaf
// names as a holder exists (a lint named after "until" is one to come), and a design rule's heading
// and its `**Held by:**` line hold no `](`: the index copies both as they are written, and a link
// written so would lead elsewhere from there.

/** The most lines a leaf holds, so that it is read whole before a change. */
export const LINE_CAP = 80;

/** The folders of `ui/design-system/` whose Markdown files are leaves. */
export const LEAF_FOLDERS = ["foundations", "components", "patterns", "words", "canvases"] as const;

/** A design rule, as its leaf writes it. */
export interface Rule {
  readonly id: string;
  readonly area: string;
  readonly title: string;
  readonly why: string | undefined;
  readonly heldBy: string | undefined;
}

/** A leaf: where it is, what it covers, its size, its design rules and its other `###` headings. */
export interface Leaf {
  /** Its path from the repository's root. */
  readonly path: string;
  /** The paths, from the repository's root, of the code that it covers; nothing where it does not open with them. */
  readonly covers: readonly string[] | undefined;
  readonly lines: number;
  readonly rules: readonly Rule[];
  /** Each `###` heading that heads no design rule. */
  readonly strays: readonly string[];
}

/**
 * The repository as the checks read it: whether a path exists, a file's text, and the names in a
 * folder.
 */
export interface Repository {
  readonly exists: (path: string) => boolean;
  readonly read: (path: string) => string | undefined;
  readonly names: (folder: string) => readonly string[];
}

/** A design rule's ID: `DS-`, its area in capitals, and three digits. */
const ID_SOURCE = String.raw`DS-([A-Z]+)-\d{3}`;
/** A design rule's heading: its ID, then its title. */
const HEAD = new RegExp(`^### (${ID_SOURCE}) (.+)`, "u");
/** A design rule's ID, wherever it is named. */
const ID = new RegExp(String.raw`\b${ID_SOURCE}\b`, "gu");
/** What opens each line of a leaf's front matter that names a path that it covers. */
const COVERED = "\n  - ";
/** A leaf's front matter: `covers: []`, or `covers:` and a line for each path that it covers. */
const FRONT = new RegExp(String.raw`^---\ncovers:(?: \[\]|((?:${COVERED}.+)+))\n---\n`, "u");
const TEST = /the test "([^"]+)" in `([^`]+)`/gu;
const LINT = /(?<!until )the lint `([a-z-]+)`/gu;
/** The folder of the rules of ast-grep, each a lint's in a language: `<word>.<language>.yml`. */
const RULES = "tools/xtask/rules";
/** A line that opens or closes a fence of code: up to three spaces, then three backticks or tildes or more. */
const FENCE = /^ {0,3}(`{3,}|~{3,})/u;
/** Returns the paths that a leaf covers, or nothing where it does not open with them. */
function covers(source: string): string[] | undefined {
  const front = FRONT.exec(source);
  return front === null ? undefined : (front[1]?.split(COVERED).slice(1) ?? []);
}

/**
 * Returns, for each line, whether it stands in a fence of code, its opening and closing lines with
 * it. A fence closes at a line of its own character alone, at least as long as the one that opened
 * it; one that never closes runs to the end.
 */
function fenced(lines: readonly string[]): boolean[] {
  let open: string | undefined;
  return lines.map((line) => {
    const mark = FENCE.exec(line)?.[1];
    if (open === undefined) {
      open = mark;
      return mark !== undefined;
    }
    if (
      mark !== undefined &&
      mark[0] === open[0] &&
      mark.length >= open.length &&
      line.trim() === mark
    ) {
      open = undefined;
    }
    return true;
  });
}

/** Reads a leaf from its path and its text; a line in a fence of code is no heading and no field. */
export function leaf(path: string, source: string): Leaf {
  const lines = source.trimEnd().split("\n");
  const inFence = fenced(lines);
  const headings = [...lines.entries()].filter(
    ([at, line]) => inFence[at] !== true && line.startsWith("### "),
  );
  const rules: Rule[] = [];
  const strays: string[] = [];
  for (const [n, [at, line]] of headings.entries()) {
    const head = HEAD.exec(line);
    if (head === null) {
      strays.push(line);
      continue;
    }
    const body = lines.slice(at, headings[n + 1]?.[0]).filter((_, i) => inFence[at + i] !== true);
    const field = (label: string): string | undefined =>
      body.find((one) => one.startsWith(label))?.slice(label.length);
    const [, id = "", area = "", title = ""] = head;
    rules.push({ id, area, title, why: field("**Why:** "), heldBy: field("**Held by:** ") });
  }
  return { path, covers: covers(source), lines: lines.length, rules, strays };
}

/** Returns whether a test file's text holds the test of the title given: a line that opens with `test("<title>",`. */
function holdsTest(text: string | undefined, title: string): boolean {
  return text?.split("\n").some((line) => line.startsWith(`test("${title}",`)) === true;
}

/** Whether a file's name is a rule of the lint given, in a language: `<word>.<language>.yml`. */
function isRuleOf(name: string, word: string): boolean {
  const parts = name.split(".");
  return parts.length === 3 && parts[0] === word && parts[1] !== "" && parts[2] === "yml";
}

/** Returns a line for each fault of what holds a design rule. */
function heldByFaults(where: string, rule: Rule, repository: Repository): string[] {
  if (rule.why === undefined || rule.heldBy === undefined) {
    return [`${where}: ${rule.id} lacks its **Why:** or its **Held by:** line`];
  }
  const tests = [...rule.heldBy.matchAll(TEST)].map(([, title = "", file = ""]) => ({
    title,
    file,
  }));
  const lints = [...rule.heldBy.matchAll(LINT)].map(([, word = ""]) => word);
  if (tests.length + lints.length === 0) {
    return rule.heldBy.includes("a reader")
      ? []
      : [`${where}: ${rule.id} names no test, and does not say "a reader"`];
  }
  return [
    ...tests
      .filter(({ title, file }) => !holdsTest(repository.read(file), title))
      .map(({ title, file }) => `${where}: ${rule.id} names "${title}", no test of ${file}`),
    ...lints
      .filter((word) => !repository.names(RULES).some((name) => isRuleOf(name, word)))
      .map((word) => `${where}: ${rule.id} names the lint \`${word}\`, which no rule is`),
  ];
}

/** Returns a line for each fault of the leaves: their size, covers, headings, IDs, holders and `](`. */
export function leafFaults(leaves: readonly Leaf[], repository: Repository): string[] {
  const faults: string[] = [];
  const seen = new Set<string>();
  for (const { path, covers: paths, lines, rules, strays } of leaves) {
    if (lines > LINE_CAP) {
      faults.push(`${path}: ${lines} lines, over the ${LINE_CAP} that a leaf holds`);
    }
    if (paths === undefined) {
      faults.push(
        `${path}: opens with no front matter: a line \`---\`, then \`covers: []\` or \`covers:\` and a line \`  - <path>\` for each path that it covers, then a line \`---\``,
      );
    }
    for (const covered of paths ?? []) {
      if (!repository.exists(covered)) {
        faults.push(`${path}: covers ${covered}, which does not exist`);
      }
    }
    for (const stray of strays) {
      faults.push(`${path}: \`${stray}\` heads no design rule, as \`### DS-<AREA>-NNN <title>\``);
    }
    if (new Set(rules.map(({ area }) => area)).size > 1) {
      faults.push(`${path}: holds design rules of more than one area`);
    }
    for (const rule of rules) {
      if (seen.has(rule.id)) {
        faults.push(`${path}: ${rule.id} is another design rule's ID`);
      }
      seen.add(rule.id);
      faults.push(...heldByFaults(path, rule, repository));
      if (rule.title.includes("](") || rule.heldBy?.includes("](") === true) {
        faults.push(
          `${path}: ${rule.id} writes \`](\` in its heading or its **Held by:** line, which the index copies as written`,
        );
      }
    }
  }
  return faults;
}

/** Returns a line for each design rule's ID that a file names and no leaf holds. */
export function idFaults(path: string, source: string, known: ReadonlySet<string>): string[] {
  return [...new Set(source.match(ID))]
    .filter((id) => !known.has(id))
    .map((id) => `${path}: names ${id}, which no leaf holds`);
}

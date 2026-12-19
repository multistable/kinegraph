// SPDX-License-Identifier: Apache-2.0
// Reads the leaves of the design system, and finds what is wrong with them.
//
// A leaf is a Markdown file under `foundations/`, `components/`, `patterns/` or `words/` of
// `ui/design-system/`. It opens with the paths of the code that it covers (`covers:`), then its
// title, then its design rules: each `### DS-<AREA>-NNN <title>`, the rule, a `**Why:**` line and a
// `**Held by:**` line. What holds a design rule is a test, named as `the test "<title>" in
// \`<file>\``, or "a reader". The laws: an ID is a design rule's alone, and every test that a
// leaf names exists.
import { dirname, join, normalize } from "node:path/posix";

/** The most lines a leaf holds, so that it is read whole before a change. */
export const LINE_CAP = 80;

/** The folders of `ui/design-system/` whose Markdown files are leaves. */
export const LEAF_FOLDERS = ["foundations", "components", "patterns", "words"] as const;

/** A design rule, as its leaf writes it. */
export interface Rule {
  readonly id: string;
  readonly area: string;
  readonly title: string;
  readonly why: string | undefined;
  readonly heldBy: string | undefined;
}

/** A leaf: where it is, what it covers, its title and its design rules. */
export interface Leaf {
  /** Its path from the repository's root. */
  readonly path: string;
  /** The paths, from the repository's root, of the code that it covers; nothing where it names none. */
  readonly covers: readonly string[] | undefined;
  readonly title: string;
  readonly lines: number;
  readonly rules: readonly Rule[];
}

/** What the checks look at: whether a path exists, and a file's text. */
export interface Look {
  readonly exists: (path: string) => boolean;
  readonly read: (path: string) => string | undefined;
}

const HEAD = /^### (DS-([A-Z]+)-\d{3}) (.+)$/u;
/** A design rule's ID, wherever it is named. */
export const ID = /\bDS-[A-Z]+-\d{3}\b/gu;
const TEST = /the test "([^"]+)" in `([^`]+)`/gu;
const LINK = /\]\(([^)\s]+)\)/gu;

/** Returns the paths of a leaf's `covers:`, or nothing where it opens without one. */
function covers(lines: readonly string[]): string[] | undefined {
  const end = lines.indexOf("---", 1);
  if (lines[0] !== "---" || end === -1) {
    return undefined;
  }
  const head = lines.slice(1, end);
  if (head.includes("covers: []")) {
    return [];
  }
  return head.includes("covers:")
    ? head.flatMap((line) => /^ {2}- (.+)$/u.exec(line)?.slice(1) ?? [])
    : undefined;
}

/** Reads a leaf from its path and its text. */
export function leaf(path: string, source: string): Leaf {
  const lines = source.trimEnd().split("\n");
  const title = lines.find((line) => line.startsWith("# "))?.slice(2) ?? "";
  const rules: Rule[] = [];
  for (const [at, line] of lines.entries()) {
    const head = HEAD.exec(line);
    if (head === null) {
      continue;
    }
    const next = lines.findIndex((other, after) => after > at && other.startsWith("### "));
    const body = lines.slice(at + 1, next === -1 ? lines.length : next);
    const field = (label: string): string | undefined =>
      body.find((one) => one.startsWith(label))?.slice(label.length);
    const [, id = "", area = "", heading = ""] = head;
    rules.push({
      id,
      area,
      title: heading,
      why: field("**Why:** "),
      heldBy: field("**Held by:** "),
    });
  }
  return { path, covers: covers(lines), title, lines: lines.length, rules };
}

/** Returns a line for each fault of what holds a design rule. */
function heldByFaults(where: string, rule: Rule, look: Look): string[] {
  if (rule.why === undefined || rule.heldBy === undefined) {
    return [`${where}: ${rule.id} lacks its **Why:** or its **Held by:** line`];
  }
  const tests = [...rule.heldBy.matchAll(TEST)];
  const missing = tests
    .filter(([, title = "", file = ""]) => look.read(file)?.includes(`test("${title}"`) !== true)
    .map(
      ([, title = "", file = ""]) => `${where}: ${rule.id} names "${title}", no test of ${file}`,
    );
  return tests.length === 0 && !rule.heldBy.includes("a reader")
    ? [...missing, `${where}: ${rule.id} names no test, and does not say "a reader"`]
    : missing;
}

/** Returns a line for each fault of the leaves: their size, covers, IDs and holders. */
export function leafFaults(leaves: readonly Leaf[], look: Look): string[] {
  const faults: string[] = [];
  const seen = new Set<string>();
  for (const { path, covers: paths, lines, rules } of leaves) {
    if (lines > LINE_CAP) {
      faults.push(`${path}: ${lines} lines, over the ${LINE_CAP} that a leaf holds`);
    }
    if (paths === undefined) {
      faults.push(`${path}: opens with no \`covers:\`, as \`covers: []\` where it covers no code`);
    }
    for (const covered of paths ?? []) {
      if (!look.exists(covered)) {
        faults.push(`${path}: covers ${covered}, which does not exist`);
      }
    }
    if (new Set(rules.map(({ area }) => area)).size > 1) {
      faults.push(`${path}: holds design rules of more than one area`);
    }
    for (const rule of rules) {
      if (seen.has(rule.id)) {
        faults.push(`${path}: ${rule.id} is another design rule's ID`);
      }
      seen.add(rule.id);
      faults.push(...heldByFaults(path, rule, look));
    }
  }
  return faults;
}

/** Returns a line for each link of a Markdown file that leads to no file of the repository. */
export function linkFaults(path: string, source: string, look: Look): string[] {
  return [...source.matchAll(LINK)]
    .map(([, target = ""]) => target.split("#")[0] ?? "")
    .filter((target) => target !== "" && !/^[a-z]+:/u.test(target))
    .filter((target) => !look.exists(normalize(join(dirname(path), target))))
    .map((target) => `${path}: links to ${target}, which does not exist`);
}

/** Returns a line for each design rule's ID that a file names and no leaf holds. */
export function idFaults(path: string, source: string, known: ReadonlySet<string>): string[] {
  return [...new Set(source.match(ID) ?? [])]
    .filter((id) => !known.has(id))
    .map((id) => `${path}: names ${id}, which no leaf holds`);
}

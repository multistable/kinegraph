// SPDX-License-Identifier: Apache-2.0
// Reads the leaves of the design system, and finds what is wrong with them.
//
// A leaf is a Markdown file under `foundations/`, `components/`, `patterns/` or `words/` of
// `ui/design-system/`. It opens with the paths of the code that it covers (`covers:`), then its
// title, then its design rules: each `### DS-<AREA>-NNN <title>`, the rule, a `**Why:**` line and a
// `**Held by:**` line. What holds a design rule is a test, named as `the test "<title>" in
// \`<file>\``, or "a reader". The laws: an ID is a design rule's alone, every `###` heading is a
// design rule's, every test that a leaf names exists, and a design rule's heading and its
// `**Held by:**` line hold no link, since the index copies both as they are written.
import { dirname, join } from "node:path/posix";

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

/** What the checks look at: whether a path exists, and a file's text. */
export interface Look {
  readonly exists: (path: string) => boolean;
  readonly read: (path: string) => string | undefined;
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
/** A line that opens or closes a fence of code: up to three spaces, then three backticks or tildes or more. */
const FENCE = /^ {0,3}(`{3,}|~{3,})/u;
/** The space before a link's target: spaces and tabs, and one line break among them at most. */
const SPACE = String.raw`[ \t]*(?:\n[ \t]*)?`;
/**
 * A link's target: in angle brackets, any text of one line but them; or else up to a space, with
 * its parentheses paired, one deep.
 */
const TARGET = String.raw`(?:<([^<>\n]+)>|(?!<)((?:[^()\s]|\([^()\s]*\))+))`;
/** A link's target, inline: after `](` and the space before it. */
const INLINE = new RegExp(String.raw`(?<=\]\()${SPACE}${TARGET}`, "dgu");
/**
 * A link's target, in a reference definition: at up to three spaces, a label in square brackets
 * that holds a letter or sign and no other square bracket, then `:` and the space before it.
 */
const REFERENCE = new RegExp(String.raw`^ {0,3}\[\s*[^\s\[\]][^\[\]]*\]:${SPACE}${TARGET}`, "dgmu");
/** A code span: a run of backticks, then text up to a run of as many, within one paragraph. */
const SPAN = /(?<!`)(`+)(?!`)(?:(?!\n[ \t]*\n)[\s\S])*?(?<!`)\1(?!`)/gu;
/** A target that is an address on the web, or of another scheme. */
const SCHEME = /^[a-z]+:/u;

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
export function fenced(lines: readonly string[]): boolean[] {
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

/** Returns a line for each fault of what holds a design rule. */
function heldByFaults(where: string, rule: Rule, look: Look): string[] {
  if (rule.why === undefined || rule.heldBy === undefined) {
    return [`${where}: ${rule.id} lacks its **Why:** or its **Held by:** line`];
  }
  const tests = [...rule.heldBy.matchAll(TEST)].map(([, title = "", file = ""]) => ({
    title,
    file,
  }));
  if (tests.length === 0) {
    return rule.heldBy.includes("a reader")
      ? []
      : [`${where}: ${rule.id} names no test, and does not say "a reader"`];
  }
  return tests
    .filter(({ title, file }) => look.read(file)?.includes(`test("${title}"`) !== true)
    .map(({ title, file }) => `${where}: ${rule.id} names "${title}", no test of ${file}`);
}

/** Returns a line for each fault of the leaves: their size, covers, headings, IDs, holders and links. */
export function leafFaults(leaves: readonly Leaf[], look: Look): string[] {
  const faults: string[] = [];
  const seen = new Set<string>();
  for (const { path, covers: paths, lines, rules, strays } of leaves) {
    if (lines > LINE_CAP) {
      faults.push(`${path}: ${lines} lines, over the ${LINE_CAP} that a leaf holds`);
    }
    if (paths === undefined) {
      faults.push(
        `${path}: opens with no \`covers:\`, as \`covers: []\` or as a line \`  - <path>\` for each path that it covers`,
      );
    }
    for (const covered of paths ?? []) {
      if (!look.exists(covered)) {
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
      faults.push(...heldByFaults(path, rule, look));
      if (rule.title.includes("](") || rule.heldBy?.includes("](") === true) {
        faults.push(
          `${path}: ${rule.id} links from its heading or its **Held by:** line, which the index copies as written`,
        );
      }
    }
  }
  return faults;
}

/** A link's target, and where it stands in its text. */
export interface Link {
  readonly at: number;
  readonly target: string;
}

/** Returns a text with each fence of code and each code span blanked, its line breaks kept. */
function outsideCode(source: string): string {
  const lines = source.split("\n");
  const inFence = fenced(lines);
  return lines
    .map((line, at) => (inFence[at] === true ? " ".repeat(line.length) : line))
    .join("\n")
    .replaceAll(SPAN, (span) => span.replaceAll(/[^\n]/gu, " "));
}

/** Returns the target that a pattern of links found, in angle brackets or not, and where it stands. */
function linked(found: RegExpExecArray): Link {
  const group = found[1] === undefined ? 2 : 1;
  return { at: found.indices?.[group]?.[0] ?? found.index, target: found[group] ?? "" };
}

/**
 * Returns each link's target of a Markdown text, inline or in a reference definition, in their
 * order, outside fences of code and code spans. A link with no target is not among them.
 */
export function links(source: string): Link[] {
  const prose = outsideCode(source);
  return [...prose.matchAll(INLINE), ...prose.matchAll(REFERENCE)]
    .map((found) => linked(found))
    .toSorted((one, other) => one.at - other.at);
}

/** Returns the file that a link's target names, or nothing where it is an anchor alone or an address. */
export function fileOf(target: string): string | undefined {
  const [file = ""] = target.split("#");
  return file === "" || SCHEME.test(target) ? undefined : file;
}

/** Returns a line for each link of a Markdown file that leads to no file of the repository. */
export function linkFaults(path: string, source: string, look: Look): string[] {
  return links(source)
    .flatMap(({ target }) => fileOf(target) ?? [])
    .filter((file) => !look.exists(join(dirname(path), file)))
    .map((file) => `${path}: links to ${file}, which does not exist`);
}

/** Returns a line for each design rule's ID that a file names and no leaf holds. */
export function idFaults(path: string, source: string, known: ReadonlySet<string>): string[] {
  return [...new Set(source.match(ID))]
    .filter((id) => !known.has(id))
    .map((id) => `${path}: names ${id}, which no leaf holds`);
}

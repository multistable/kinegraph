# The review standard

What a read of a change to this repository reports, by a person or an agent. Every reader loads it whole; the hubs hold the rules a change is held to.

## What a read takes in

The change, the tree, git's history and the pull request: its description, its commits, its checks and its threads. Nothing else. The rules are in [`AGENTS.md`](AGENTS.md), the hub nearest each changed file, and the two skills under `.agents/skills/`.

## What a finding is

"Finding" and "fault" are as the `## Language` of [`AGENTS.md`](AGENTS.md) says. A reader reports a finding only when it names the input or state that reaches the fault:

- a wrong answer or a crash, on a path that input reaches;
- a broken promise of a published form: an exit code, a field, a line a reader parses;
- an answer that depends on order: one input, two runs, two results;
- a rule a hub or a skill states, broken where its holder is "a reader";
- a test that does not bite, by the duty below.

"This could go wrong", with no input, is not a finding.

## Severity

- **High:** the fault is on a path a user or CI reaches. Fixed, or declined with its reason, before the change merges.
- **Medium:** a real fault on a path few inputs reach, or a check below that fails.

No third severity and no style: nothing on format, taste in names, or what you would have written.

## The duty that a test bites

Repeat the breaks the description names, as "A test bites" in `writing-tests` asks; a judgment with no named break is a finding.

## What only a reader holds

Every rule a guide marks "Held by a reader". Most often missed: where a test stands (`writing-tests`), what a sentence that says something is held must name (`AGENTS.md`'s Rules), and closed sets (`coding-style`).

## Out of scope

- What `cargo xtask verify` already reports: its findings are on every pull request.
- Generated files and lock files.
- A fault the change did not make worse.

## The checks on every pull request

Report each that fails as a Medium finding, with its evidence.

1. **A stale hub:** the change adds, drops or renames what the nearest `AGENTS.md` states, and that hub is not in the change.
2. **Scope beyond the task:** a changed file the description does not explain.
3. **A check weakened:** a test removed, skipped or loosened, or a lint lowered, with no reason given for that exact change.
4. **Written twice:** a function, type or constant the tree already holds. Give the path of the one that exists.
5. **A word with no home:** a public name whose concept no home states (a context's home is its page of `docs/spec/`; any other part's is its hub's `## Language`, or the page or guide that §3 of `docs/spec/contexts.md` names for it), or a word one says it never uses.

## Depth

Whoever starts the read chooses it: `medium` for a change to documents alone, `high` by default, `xhigh` for a change to `tools/xtask/`, `tools/hooks/` or `.github/workflows/`. A depth never means a second read.

One whole read, by a reader who wrote none of the change, then a `follow-up` of the fixes alone. A finding of the `follow-up` that is not High gets its verdict, and a fix of it needs no other read. A `second` whole read is owed only for a seam, a stored format, or after a High finding.

## The record

Each finding gets one verdict: fixed, declined with its reason, or deferred with where it went. Each read then leaves one line as a comment on the pull request:

```text
- <first|second|follow-up> · <depth> · <lines> lines · head <commit> · <min> min · <n> findings: fixed <a>, declined <b>, deferred <c>
```

For example:

```text
- first · high · 412 lines · head 1a2b3c4 · 30 min · 4 findings: fixed 3, declined 1, deferred 0
```

The head is the exact commit read, with one exception. A `follow-up` with a finding that was fixed with no other read leaves its line once those fixes are in, and names the head that holds them. That head adds to the commit read those fixes alone, beside a merge of `main` that needed no resolution by hand: any other commit is read. Every count is written, zeros too; one finding is `1 finding`. A declined or deferred finding gives its reason on a line beneath.

## What a reader never does

Merge, approve, or apply a mend: a reader reports, and the change's author fixes. [`GOVERNANCE.md`](GOVERNANCE.md) says who merges.

---
name: writing-clis
description: "How a leaf of the program `kinegraph` is written, and a refusal that a caller reads: the line and its exits, reasons and who clears them, how an invocation's words are read, what a leaf declares, bounds and `--out`, next actions, a leaf that stays, and the census. Use before you add or change a leaf, a call of the API, a reason or a refusal, before a page or a guide quotes an invocation of `kinegraph`, and before you change `docs/spec/cli.md`."
---

# Writing a leaf

The [command line page](../../../docs/spec/cli.md) states the shape: the line and its fields, the exit classes, the reasons, how words are read, what `describe` returns, the tree, the bounds, the reading contract, the record of each invocation, and the laws with the census that holds them. This skill holds what an author does to meet it, and repeats no field: where a rule needs one, it names the section. Its first reader is the author of a leaf, and of a call of the API, since every call has a leaf.

Each rule is numbered and ends with what holds it. Where that is a reader, the census check that the page names for the rule is said beside it (command line §14), so that a reader knows what to look for.

## The principles

1. **One line, or one stream.** Every invocation that asks for the line is answered with exactly one JSON object on standard output, and nothing else is written there; a leaf that stays writes a stream of them instead (§1). Held by a reader. The page's law is F1.
2. **One form for a result and for a refusal.** A result carries `result`; a refusal carries `error` and `fix`; both carry `ok`, `command` and `next_actions` (§2). Held by a reader. The page's law is F3.
3. **The answer names what to do next.** A next action is a literal invocation, made from what the program or a server found, never from a word as the caller wrote it (§2, §10). Held by a reader. The census's checks are *next actions after success* and *next actions run*.
4. **Standard output is for a program.** A program never reads standard error for a value, and a leaf puts nothing on standard output but its line (§1). Held by a reader.
5. **The reader's attention is bounded.** A refusal's line is 4,096 bytes at most and a result's 8,192; what is longer is given in part with a count, or whole in the file that `--out` names (§10). Held by a reader. The census's check is *budgets*.
6. **A refusal is data.** It has a code, which sets the exit; a reason; details under the keys that the reason states; a fix; and `answers`, who can clear it (§2, §5). A caller branches on these and on the exit, never on a message. Held by a reader. The census's check is *reasons answer*.
7. **The program describes itself.** `describe` gives the program and each leaf, and `<path> --help` is the same answer (§7). Held by a reader. The page's law is F3.
8. **A repeat is noticed once, below every leaf.** The record of each invocation counts a refusal that repeats, and gives the third unchanged one as `unchanged_retry` (§12); no leaf counts or retries its own repeats. Held by a reader.
9. **A leaf neither builds a client nor writes.** It returns its outcome; one place reads the words, asks the server, writes the line and sets the exit. Held by a reader.
10. **The program and the server are one build.** A server's problem is carried whole (§5), so the reasons are one list, and `kinegraph describe` and `GET /v1/describe` give one description. No table maps a server's reasons to the program's. Held by a reader. The page's law is F2.

A credential is never an argument: it comes from a variable or a file, and is read at each invocation (§6). Held by a reader. The page's law is F4.

## The rules of a leaf

11. **A leaf that gives one call of the API is named `<context> <call>`,** the context's name, then the call's own name from the API page; a leaf that asks no server keeps its own name, and a leaf that composes says so in its description (§8). There is one leaf for each act, and no second name. Held by a reader. The census's check is *parity*.
12. **A leaf takes its call's members by their own names:** what it works on is positional, as its template says, and every other member is an option of the member's name, with a hyphen for each underscore (§8). Held by a reader. The census's check is *parity*.
13. **A call lands with its leaf.** A change that adds a call to the [API page](../../../docs/spec/api.md) adds its leaf to the tree of §8 in the same change, or adds the call to the list of calls that no hand makes (§14), with who makes it. Held by a reader. The census's check is *parity*.
14. **A leaf lands with what quotes it.** A change to a leaf's path, its options or its arguments changes, in the same change, each page, hub and skill that quotes an invocation of it, so that every quoted invocation runs as it is written. Held by a reader.
15. **A screen lands after its leaves.** A screen of the web page shows and does nothing that a leaf does not, and is built once the leaves that it shows are in the tree. Held by a reader.
16. **A leaf is its entry in the tree and a function.** The entry is what `describe <path>` gives (§7): its path, description, template, parameters, the name of its result's schema, examples, effect, permissions, time limit, whether it asks a server, whether it stays, its events, and its reasons. The function takes the parsed arguments and returns an outcome. A leaf declares the effect of its plain form, and an option that makes the effect stronger declares its own, which the description says. Held by a reader. The census's check is *effects are declared*.
17. **A leaf that asks a server reaches it through the API alone,** as any other client does, and imports no context; so it can do nothing that another client could not. Where a crate goes is [`architecture`](../architecture/SKILL.md)'s. Held by a reader.

## When to read which reference

| You are | Read |
|---|---|
| choosing what a leaf prints, and how it exits | [the line and its exits](references/line-and-exits.md) |
| adding a reason, wording a refusal, or a call's refusal on the server's side | [reasons and refusals](references/reasons-and-refusals.md) |
| choosing a leaf's arguments and options | [reading words](references/reading-words.md) |
| writing a leaf's entry in the tree | [describing a leaf](references/describing-a-leaf.md) |
| answering a list, a long result or a count | [bounds and `--out`](references/bounds-and-out.md) |
| choosing what follows a line | [next actions](references/next-actions.md) |
| writing a leaf that stays | [streams](references/streams.md) |
| checking a leaf before review | [the census](references/census.md) |

## Before you finish

- The leaf's entry is in the tree of §8, its effect in the table's column, and its page says what it works on.
- Each reason that it can meet is in a table of §5 or of the page that states the leaf, with its code, its details and `answers`.
- Each next action that it gives runs as it is written.
- Each page and guide that quotes an invocation of the leaf quotes one that runs.
- `cargo xtask verify` passes.

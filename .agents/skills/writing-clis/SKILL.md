---
name: writing-clis
description: "How a leaf of the program `kinegraph` is written, and a refusal that a caller reads: the line and its exits, reasons, how an invocation's words are read, what a leaf declares, bounds and `--out`, next actions, a leaf that stays, and the census. Use before you add or change a leaf, a call of the API, a reason or a refusal, before a page or a guide quotes an invocation of `kinegraph`, and before you change `docs/spec/cli.md`."
---

# Writing a leaf

The [command line page](../../../docs/spec/cli.md) states the shape: the line and its fields, the exit classes, the reasons, how words are read, what `describe` returns, the tree, the bounds, the reading contract, what a session keeps of its invocations, and the laws with the census that holds them. This skill holds what an author does to meet it, and repeats no field: where a rule needs one, it names the section. Its first reader is the author of a leaf, and of a call of the API, since every call has a leaf.

Each rule is numbered and ends with what holds it. Where that is a reader, the name under which the census holds the rule is said beside it (command line §14), so that a reader knows what to look for.

## The principles

1. **One line, or a leaf's events.** Every invocation that asks for the line is answered with exactly one JSON object on standard output, and nothing else is written there; a leaf that stays writes events instead (§1). Held by a reader. The page's law is F1.
2. **One form for a result and for a refusal.** A result carries `result`; a refusal carries `error` and `fix`; both carry `ok`, `command` and `next_actions` (§2). Held by a reader. The page's law is F1.
3. **The answer names what to do next.** A next action is a literal invocation, made from what the program or a server found, never from a word as the caller wrote it (§2, §10). Held by a reader. The census holds it as *next actions after success* and *next actions run*.
4. **Standard output is for a program.** A program never reads standard error for a value, and nothing is put on standard output but the line, or the events of a leaf that stays (§1). Standard error is quiet: by default warnings and worse, more under `--verbose` or `KINEGRAPH_LOG`, and the rendering of a refusal where one is asked for (§1). Held by a reader. The census holds it as *standard error is quiet*.
5. **The reader's attention is bounded.** A line and an event keep within the bounds of §10; what is longer is given in part with a count, or whole in the file that `--out` names. Held by a reader. The census holds it as *budgets*.
6. **A refusal is data.** It has a code, which sets the exit; a reason; details under the keys that the reason states; and a fix (§2, §5). A caller branches on these and on the exit, never on a message. Held by a reader.
7. **The program describes itself.** `describe` gives the program, each leaf, and each name of the six kinds of §7; the bare program lists the first words, and first words list the leaves under them; `<path> --help` is the same answer as `describe <path>` (§7). Held by a reader. The page's law is F3. The census holds it as *names are described* and *the listing*.
8. **A repeat is noticed once, below every leaf.** The program counts a refusal that a session meets again (`attempts`), and gives the third unchanged `usage` refusal as `unchanged_retry` (§12); a leaf never counts or retries its own repeats. Held by a reader.
9. **A leaf neither builds a client nor prints.** The program prints the line, takes the events of a leaf that stays, and writes the file of `--out`. A leaf returns a result or a refusal; the program reads the words, gives the leaf its client and sets the exit. Held by a reader.
10. **The program and the server are one build.** A server's problem is carried whole (§5), so the reasons are one list, and `kinegraph describe` and `GET /v1/describe` give one description. No table maps a server's reasons to the program's. Held by a reader. The page's law is F2.

A credential is never an argument: it comes from a variable or a file, and is read at each invocation (§6). Held by a reader. The page's law is F4.

## The rules of a leaf

11. **A leaf that gives one call of the API is named `<context> <call>`,** the context's name, then the call's own name from the API page; a leaf that asks no server keeps its own name, and a leaf that composes says so in its description (§8). There is one leaf for each act, and no second name. Held by a reader. The census holds it as *parity*.
12. **A leaf takes its call's members by their own names:** what it works on is positional, as its template says, and every other member is an option of the member's name, with a hyphen for each underscore (§8). Held by a reader. The census holds it as *parity*.
13. **A call lands with its leaf.** A change that adds a call to the [API page](../../../docs/spec/api.md) adds its leaf to the tree of §8 in the same change, or adds the call to the list of calls that no leaf gives (§14), with who makes it. Held by a reader. The census holds it as *parity*.
14. **A leaf lands with what quotes it.** A change to a leaf's path, its options or its arguments changes, in the same change, each page, hub and skill that quotes an invocation of it, so that every quoted invocation runs as it is written. Held by a reader.
15. **A screen lands after the command line's leaves.** A screen shows and does nothing that the command line's leaves do not, but signing a person in and out, which a browser alone does (API §7.4), and is built once the command line's leaves that it shows are in the tree. Held by a reader.
16. **A leaf is its entry in the tree and a function.** The entry is what `describe <path>` gives, with the fields of §7. The function takes the parsed arguments and returns a result or a refusal. A leaf declares the effect of its plain form, and an option that makes the effect stronger declares its own, which the description says. Held by a reader. The census holds it as *effects are declared*.
17. **A leaf that asks a server reaches it through the API alone,** as any other client does, and imports no context; so it can do nothing that another client could not. Where a crate goes is [`architecture`](../architecture/SKILL.md)'s. Held by the check `map` for what it imports, where no line of `[imports-also]` names its crate; that a crate so named holds no leaf that asks a server, and the rest, by a reader.

## When to read which reference

| You are | Read |
|---|---|
| choosing what a leaf prints, and how it exits | [the line and its exits](references/line-and-exits.md) |
| adding a reason, wording a refusal, or a call's refusal on the server's side | [reasons and refusals](references/reasons-and-refusals.md) |
| choosing a leaf's arguments and options | [reading words](references/reading-words.md) |
| writing a leaf's entry in the tree | [describing a leaf](references/describing-a-leaf.md) |
| answering a list, a long result or a count | [bounds and `--out`](references/bounds-and-out.md) |
| choosing what follows a line | [next actions](references/next-actions.md) |
| writing a leaf that stays | [leaves that stay](references/leaves-that-stay.md) |
| checking a leaf before review | [the census](references/census.md) |

## Before you finish

- The leaf's entry is in the tree of §8, its effect in the table's column, and its page says what it works on.
- Each reason that it can meet is in a table of §5 or of the page that states the leaf, with its code, who answers it (`caller` or `server`, §2), its details and its fix.
- Each next action that it gives runs as it is written.
- Each page and guide that quotes an invocation of the leaf quotes one that runs.
- `cargo xtask verify` passes.

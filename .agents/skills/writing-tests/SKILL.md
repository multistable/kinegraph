---
name: writing-tests
description: "How a test is written here, in Rust, Python and TypeScript: the three parts that every test says, where a test stands, how long it may take, and the duty that it bites. Use before you write or change a test, before you change code that a test holds, when `cargo xtask verify` prints `ast-grep/test-in-three-parts` or `test`, and before a pull request says that something is tested."
---

# Writing tests

The form is that of `.agents/skills/coding-style/SKILL.md`: a rule states its principle once, its mechanics follow for Rust, Python and TypeScript, and each ends with what holds it, or with "a reader" where no tool does.

## A test says its scenario in three parts

A reader must be able to judge a test without its body, and to tell a wrong test from wrong code.

1. One sentence: what holds. It is the rule that the test proves, in the present tense.
2. `Scenario:` and what is done.
3. `Expected behavior:` and a list, with an item for each thing that the test asserts.

```rust
/// The answer and the map name the same contexts, in one order, and say the same of each.
///
/// Scenario: the contexts of the answer are compared with those of `crates/map.toml`.
///
/// Expected behavior:
/// - nothing disagrees;
/// - there are six.
#[test]
fn the_answer_and_the_map_agree() {
```

- **In Rust:** `///` lines directly above `#[test]`, or above an attribute that ends in `::test`. Held by `ast-grep/test-in-three-parts`, which reads the sentence and the two labels. The list under `Expected behavior:` is held by a reader.
- **In Python:** the docstring of each `test_*` function of a `test_*.py` file: the sentence on its first line, an empty line, then `Scenario:`. Held by `ast-grep/test-in-three-parts`.
- **In TypeScript:** a `/** */` comment directly above each `test(` and `it(` of a `*.test.ts` or `*.test.tsx` file: the sentence on its second line, and the list directly under `Expected behavior:`. A test stands at the file's top level, never inside `describe(`: there the rule asks for the comment at the margin, and Prettier indents it. Held by `ast-grep/test-in-three-parts` and the check `layout`.

The two labels are exact. The rule reads the form alone. That the list says what the body asserts, and all of it, and that the test's name is the sentence in short, such as `the_answer_and_the_map_agree`: held by a reader.

## A test stands where a reader of the code looks for it

- **In Rust:** a crate's tests are one program. `tests/<crate>/main.rs`, in the crate's folder, names a file beside it for each behaviour, as `mod <behaviour>;`. A file is named for what the code does, such as `crates/utils/listen/tests/listen/stops.rs`, and what several files share is a file of its own. A test asks its crate as a user does: through what the crate exports, or by running the program. A test starts no file that its own process has written, since on Linux a program that another of its threads starts holds the file open for writing until it runs, and the system refuses the start as busy: it hands a script to `/bin/sh` to read, or names a program that the system holds. One that can only ask a private item stands beside that item in `src`, in `#[cfg(test)] mod tests`, and a reader weighs whether it had to. Held by a reader.
- **In Python:** as the rule of [`python/AGENTS.md`](../../../python/AGENTS.md) on a test file says.
- **In TypeScript:** `typescript/kinegraph/tests/<module>.test.ts` for `typescript/kinegraph/src/<module>.ts`. Held by a reader.

## A test is quick, and quiet

A slow test is run less often, and a warning that passes is a fault that nobody reads.

- **In Rust:** nothing bounds a test's time. Held by a reader. A test may `unwrap`, `expect`, panic and index, since its failure is the panic: `clippy.toml` admits them in tests alone.
- **In Python:** a test fails after 4 seconds and on any warning, and one that is expected to fail and passes fails too. Held by the settings `timeout`, `filterwarnings` and `xfail_strict` in `[tool.pytest.ini_options]` of `python/pyproject.toml`.
- **In TypeScript:** a test fails after 4 seconds. Held by the setting `--testTimeout` in `typescript/kinegraph/package.json`.

## A test bites

A test that cannot fail proves nothing. A change adds judgments: a branch that refuses, a bound, a case of a match, a rule. Break each with a change of one line, see a test fail that you can name, and put the line back. Where the break fails no test, the judgment has none: write it.

An example that was run: in `tools/hooks/pre-push`, put `:` in place of the line that refuses a push to `main`. Then `a_push_that_cannot_be_taken_back_is_refused` fails, since that push arrives.

The author says in the pull request, for each judgment that the change adds, which line was broken and which test failed. A reader can then repeat it.

For a rule, the break is its planted fault, and `tools/AGENTS.md` says how to plant one. The duty is the same in the three languages. Held by a reader.

## A failing test is mended at its cause

Make the code do what the test expects, or change the test where what it expects is wrong, and say in the pull request which it was. No test is skipped, loosened or deleted to pass. Held by a reader; in TypeScript a skipped test is refused by `oxlint/vitest/no-disabled-tests`.

## Commands

Put `target/tools/bin` first on your `PATH` for the last two. Run one heavy command at a time.

```sh
cargo xtask verify --member crates  # every check of the member, its tests among them
cargo test --package kinegraph-listen stops  # the tests of one crate whose names hold a word
uv run --directory python --locked pytest kinegraph/tests/formats/test_describe.py  # one file's tests in Python
pnpm --dir typescript/kinegraph run test tests/describe.test.ts  # one file's tests in TypeScript
```

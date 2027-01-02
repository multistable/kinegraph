---
name: coding-style
description: "The rules of all code here, each stated once, with how Rust, Python and TypeScript hold it: layout, lints, types, imports, closed sets, failures, documentation, suppressions, sizes and generated files. Use before you write or change any .rs, .py, .ts or .tsx file or a tool's settings, when `cargo xtask verify` prints a finding, and when you are unsure how to type, document, bound or silence something."
---

# Coding style

One set of rules for three languages. A rule states its principle once, in words that hold for any language, and its mechanics follow under "In Rust", "In Python" and "In TypeScript". Each ends with what holds it: a check of `members.toml`, the word that `cargo xtask verify` prints in brackets, a setting, a test, or "a reader" where no tool does. A rule that a reader holds is no less the rule.

Run `cargo xtask verify --fast` after each change. A finding is one line, `[rule] path:line: what is wrong — fix: what to do`: do what it says, and silence nothing. A test is written as `.agents/skills/writing-tests/SKILL.md` says.

## A tool lays out every file

No file is laid out by hand. A tool lays a line out to 100 characters; in Python a comment too.

- **In Rust:** `cargo fmt --all`. Held by the check `rustfmt`.
- **In Python:** `uv run --directory python --locked ruff format`. Held by the check `layout`, and a comment's length by the check `ruff`.
- **In TypeScript:** Prettier, by the command in the `fix` of the member's check. Held by the check `layout`.

## Every lint is on, and each exception stands in the settings with its reason

Change the code, never the settings: an exception is for a rule that is wrong for all the code here, or for one named file, and its reason stands beside it.

- **In Rust:** clippy's `all` and `pedantic`, and the single lints of `[workspace.lints]` in the root `Cargo.toml`, with their thresholds in `clippy.toml`. Held by the check `clippy`.
- **In Python:** every family of ruff's rules, less the `ignore` list of `python/pyproject.toml`. Held by the check `ruff`.
- **In TypeScript:** four of oxlint's groups whole, with the rules that read types, as `.oxlintrc.jsonc` lists them. Held by the check `lint`.

## Every name is typed, with no way round

What is not known is typed as unknown, and the code narrows it before use.

- **In Rust:** the compiler, and no `unsafe`. Held by `rustc/unsafe_code`.
- **In Python:** pyright, strict, over the packages and their tests. Neither `Any` nor `cast`: take `object`, and narrow it. Held by the check `pyright` and `ruff/TID251`. A value that a library gives as `Any` is read and narrowed in one place. Held by a reader.
- **In TypeScript:** the compiler, strict, with the options of `tsconfig.base.json`. No `any`, no `!` after a value, and no `as` in place of narrowing. Held by the check `tsc`, `oxlint/typescript/no-explicit-any`, `oxlint/typescript/no-non-null-assertion` and `oxlint/typescript/no-unsafe-type-assertion`.

## A part imports only what is below it, in one listed order

- **In Rust:** the order of `crates/map.toml`, from the top down. Held by the check `map`; for a dependency of tests alone, by a reader.
- **In Python:** the order of `[tool.importlinter]` in `python/pyproject.toml`: a list of the package's four folders, and one inside each. Held by the check `imports`.
- **In TypeScript:** the same order as the map's. Held by the check `map`, for a relative path that stands on one line with the word that imports it; for any other, by a reader. Another package is read through its `exports` alone, as `typescript/kinegraph/package.json` names them. Held by `tsc/TS2307` for a path by the package's name; a relative path that leaves the package by the check `map`, where it stands on such a line.

## The six contexts have one name each, in every language

The names are those that `crates/map.toml` lists, and what belongs to a context is named for it.

- **In Rust:** `crates/contexts/<context>/`. A crate there in a folder that names no context is refused by the check `map`. That the program's description names the map's six: held by `the_answer_and_the_map_agree`.
- **In Python:** `kinegraph.formats.<context>`, a folder of `kinegraph/formats/`. One there that names no context is refused by the check `map`, and a folder or a module at the package's top that the order does not list by the check `imports`.
- **In TypeScript:** `kinegraph/<context>`, a folder of the package's `src/`. One there that names no context is refused by the check `map`.

## Alternatives are a closed set, and a new case breaks the build

Every case is matched by its name. A branch for "anything else" hides the next case from the compiler, and a boolean parameter is two cases without names.

- **In Rust:** an `enum`, and a `match` with no `_` arm. Held by `clippy/wildcard_enum_match_arm` and `clippy/match_wildcard_for_single_variants`. A pattern of a case names each field, never `..`: held by `ast-grep/closed-set`. No boolean parameter: held by `clippy/fn_params_excessive_bools`.
- **In Python:** a union or an `Enum`, and a `match` over all of it. Held by `pyright/reportMatchNotExhaustive`; no positional boolean, by `ruff/FBT001`. A `case _:`, or a bare name, ends it only as `case _: assert_never(<value>)`, by `ast-grep/closed-set`. `match` is kept for a closed set: a value of no closed set, such as a text, a number or a mapping, is told apart with `if` and `elif`, since a `match` over it is whole only with a `case _:`. Held by `ast-grep/closed-set`.
- **In TypeScript:** a union with a tag, and a `switch` over the tag. Held by `oxlint/typescript/switch-exhaustiveness-check`. No boolean parameter: held by a reader.

## A failure is told by its type, never by its words

A caller must be able to do something else for each failure without reading a message. A refusal that a caller acts on carries a code, the same in every language. Held by a reader.

- **In Rust:** a `Result` whose error is an enum or a struct of the crate, with a case for each thing that a caller does otherwise: never a text, never `Box<dyn Error>`. Held by `ast-grep/typed-failure` in a crate's source under `crates/`; in the tool and in an example, by a reader. Nothing panics outside a test: no `unwrap`, `expect`, `panic!` or index. Held by `clippy/unwrap_used`, `clippy/expect_used`, `clippy/panic` and `clippy/indexing_slicing`.
- **In Python:** raise a class that the package defines, which may be a subclass of a built-in one. Held by `ast-grep/typed-failure` and `ruff/TRY002`. Catch by class, never everything. Held by `ruff/BLE001`.
- **In TypeScript:** throw a class that the package defines and that extends `Error`, and read a caught value as `unknown`. Held by `ast-grep/typed-failure`, `oxlint/typescript/only-throw-error` and `oxlint/typescript/use-unknown-in-catch-callback-variable`. A refusal that a caller handles is returned, as a case of a tagged union. Held by a reader.

## Every file opens with what it is, and every public name is documented

The licence line is the first, and the file's text starts on the second. It says what the file is, why it exists, and each law it keeps where it keeps one: what a caller may rely on, and what no change may break. A doc comment is full sentences in the third person: "Returns the …", never "Return the …". A text holds for its code: change it in the change that makes it false. What a text says: held by a reader. That it is there: held by these.

- **In Rust:** `//!` for the file and `///` for an item. Held by `ast-grep/opening-text`, `rustc/missing_docs` for what a crate exports, and `rustdoc/broken_intra_doc_links` for a link. The text of a private item: held by a reader.
- **In Python:** a docstring for the module and for each public class and function. Held by ruff's family D, such as `ruff/D100` and `ruff/D103`, and by `ast-grep/opening-text` for a module whose name opens with an underscore.
- **In TypeScript:** a `//` comment for the file, and `/** */` above each export under `src`. Held by `ast-grep/opening-text` and `ast-grep/documented-export`.

## A suppression is in place, names its rule and says why

It silences one line or one item, never a file, and it fails once it silences nothing. That its reason is true: held by a reader. No rule of our own is ever silenced: `tools/AGENTS.md` says why.

- **In Rust:** `#[expect(<lint>, reason = "<reason>")]` on the item, never `#[allow]`, and never `#![…]` for the file. Held by `clippy/allow_attributes`, `clippy/allow_attributes_without_reason`, `rustc/unfulfilled_lint_expectations` and `ast-grep/suppression-in-place`.
- **In Python:** `# noqa: <rule> -- <reason>` and `# pyright: ignore[<rule>] -- <reason>`. A `# type: ignore` silences nothing here. Held by `ruff/PGH003`, `ruff/PGH004`, `ruff/RUF100`, `pyright/reportUnnecessaryTypeIgnoreComment`, `ast-grep/suppression-in-place` and `ast-grep/suppression-reason`.
- **In TypeScript:** `// oxlint-disable-next-line <plugin>/<rule> -- <reason>`, and for the compiler `// @ts-expect-error: <reason>` alone. Held by `oxlint/unicorn/no-abusive-eslint-disable`, `oxlint/typescript/ban-ts-comment`, `ast-grep/suppression-in-place` and `ast-grep/suppression-reason`. One that silences nothing: held by the check `lint`.

## A function, a file and a folder have a size limit

A function holds 80 lines, counted without blank and comment lines, a file 500, and a folder 15 files of code. Split by what the parts are, not to pass. The folder, in every language: held by the check `folder-size` of each member that holds code.

- **In Rust:** a function: held by `clippy/too_many_lines`. A file: held by `ast-grep/file-size`.
- **In Python:** a function, without its docstring: held by `ast-grep/function-size`. One of more than 50 statements: held by `ruff/PLR0915`. A file: held by `ast-grep/file-size`, but for the generated models that [its rule](../../../tools/xtask/rules/file-size.python.yml) names.
- **In TypeScript:** `oxlint/eslint/max-lines` counts every line of the file. Held by `oxlint/eslint/max-lines-per-function` and `oxlint/eslint/max-lines`.

## A library says nothing by itself, and is handed the time

Only a program's `main` writes to a stream. What needs the time takes a value that gives it, and nothing sleeps: it waits on an event.

- **In Rust:** the streams, the clock and the sleep are listed in `clippy.toml`. Held by `clippy/print_stdout`, `clippy/print_stderr`, `clippy/dbg_macro` and `clippy/disallowed_methods`.
- **In Python:** no `print`: held by `ruff/T201`. The clock and the sleep: held by a reader.
- **In TypeScript:** no `console`: held by `oxlint/eslint/no-console`. The clock and the sleep: held by a reader.

## A generated file is never edited

Change its source, run its generator, and commit what it writes.

- **In Rust:** `contracts/schemas/`, `contracts/reasons.json` and `contracts/rules.json`, written from the types of the crates of `crates/formats`, and `settings.v1.json` among them from the table of `crates/cli/settings`, by `cargo run --package kinegraph-output --example schemas`. Held by the check `schemas`.
- **In Python:** the models of `python/kinegraph/src/kinegraph/formats/`, each of which names its generator at its head. Held by the checks that `python/AGENTS.md` lists.
- **In TypeScript:** `typescript/kinegraph/src/describe.ts`, which names its generator at its head. Held by the check `types`.

## One configuration for each tool, and one lock for each project

A second file of settings for the same tool is a second set of rules.

- **In Rust:** the root `Cargo.toml`, `clippy.toml`, `rust-toolchain.toml` and `Cargo.lock`. Held by a reader.
- **In Python:** `python/pyproject.toml` and `python/uv.lock`, for `packaging/` too. Held by a reader.
- **In TypeScript:** `tsconfig.base.json`, `.oxlintrc.jsonc` and `.prettierrc.yaml` at the root, and a lock for each of the two projects, `typescript/kinegraph/pnpm-lock.yaml` and `ui/pnpm-lock.yaml`. Held by a reader.

## One word for one thing

A context's words belong under `## Language` on its page of `docs/spec/`; any other part's under its hub's, or on the page or guide that §3 of [`docs/spec/contexts.md`](../../../docs/spec/contexts.md) names for that part. Inside a context, a word that the context owns has one meaning; a word that it reads from another context, and a plain word, are not bound by this. An owned word keeps a second sense inside its context only where its rows in §3 say so, as the rows for port and for process do. Inside the context or the part that owns a word, it is used in that sense in names, comments and messages, and nothing else is called by it, save where its rows in §3 say so. Where contexts share a word, each keeps its own sense, and §3 gathers what the contexts' pages name under "Translates at", with other shared words met so far. Held by a reader.

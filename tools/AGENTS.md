`tools/` holds what judges the repository, as `## Map` lists. It is no member, as the root hub says, and the checks of `[member.crates]` judge its crates.

## Rules

- **A check is data:** the tool knows no member's command; add one to `members.toml`, with its `report` and its `fix`. Held by a reader.
- **A finding has one form,** `[rule] path:line: what is wrong — fix: what to do`, whatever tool found the fault, and only `tools/xtask/src/reports.rs`, with `tools/xtask/src/reports/cargo.rs` for cargo, reads a tool's own form. Held by `a_fault_is_one_line_in_each_form` and `what_a_tool_prints_of_a_fault_becomes_a_finding`.
- **A tool that could not judge is neither a pass nor a finding:** the run says which tool failed, and exits 2 unless it has a finding too. Held by `a_tool_that_could_not_judge_is_a_failed_tool`.
- **A run of CI is green only when every job succeeded,** and `ci-ok` says so. A job cancelled or skipped judged nothing, so the run has no verdict and runs again. Held by `only_a_run_whose_every_job_succeeded_is_green`. That `ci-ok` waits for every job of `.github/workflows/ci.yml`, and runs however they end: held by `every_job_is_judged_however_it_ends`.
- **CI keeps nothing that a pull request made:** the tools' cache is written from `main` alone. Held by `the_cache_is_written_from_main_alone`.
- **What asks a registry is tried three times,** by `.github/thrice.sh`, or by the runner for a service, and what judges a change is run once. Held by `a_pull_is_tried_three_times` and a reader.
- **A red job of shell steps says which step failed and what to read.** A step added to one has an id, and a line in its job's step `Say what to read`. Held by `a_red_job_says_what_to_read`.
- **A run past its budget warns, and fails nothing.** `ci-ok`'s summary has each job's time. Held by `a_slow_run_warns_and_fails_nothing`.
- **`deny.toml` names the licences, the one registry, each supplier's library with the crates alone that may name it, and each advisory passed by, by its number and with why.** Held, that other licences, registries and libraries are refused, by `a_dependency_is_held_to_the_policy`; which a line names, and that an advisory not passed by, or an entry no crate answers to, fails the reading, by a reader, as a test of it would need the advisories' database.
- **What is of no member is scanned by the job `scans`:** the workflows by zizmor, each file's licence by reuse, which `tools/xtask/reuse.txt` pins by hash and no lock file holds, the commits of a change by betterleaks, which must first find a secret made for the run, and, on a pull request that changes a lock file or `deny.toml`, the advisories, by `daily.yml`'s four commands. Held by `each_scan_refuses_its_fault`, `a_scan_that_misses_its_canary_is_not_trusted` and `the_advisories_are_read_where_a_change_moves_what_they_read`.
- **Words that ask for nothing are refused,** so no empty run reads as a clean one. Held by `words_that_ask_for_nothing_are_refused`.
- **A rule enters with its planted fault,** under `tools/xtask/planted/`. Held by a reader. That each planted fault is refused at its line, by its own rule alone, so that a setting that is loosened and a check that is dropped both fail: held by `each_planted_fault_is_refused_by_its_own_rule_alone`.
- **A rule of our own is one file for each language,** `tools/xtask/rules/<rule>.<language>.yml`, and its message ends with a line `help:` that says the mend. A rule that cannot be written for a language says at its head what holds it there. Held by a reader.
- **No file spells ast-grep's comment that passes over a line,** a guide included: describe it, as this sentence does. ast-grep reads it on a first line before an empty one as for the whole file, which no rule can refuse, so a search of the tree refuses its words outside `tools/xtask/rules` and `tools/xtask/planted`. Held by `each_planted_fault_is_refused_by_its_own_rule_alone`.
- **A pinned tool is the archive that its pin names,** by an address that holds the version, and the SHA-256 of its bytes. Held by `an_archive_that_is_not_the_pinned_one_is_not_unpacked` and `an_address_is_of_its_version`.
- **No release younger than 14 days is taken,** as a bad one is most often withdrawn in its first days. A younger one is taken where it mends an advisory of the version before it, and the line above it says which. Held by the setting `exclude-newer` in `python/pyproject.toml`, and the setting `minimumReleaseAge` in `typescript/kinegraph/pnpm-workspace.yaml` and `ui/pnpm-workspace.yaml`. For a crate and a pin: held by a reader.
- **A dependency is locked:** its lock file is committed, the checks run with `--locked` and a member's `prepare` with `--frozen-lockfile`, as `members.toml` shows. A crate's dependency is taken with `default-features = false`, and names the features it needs. Held by a reader.
- **Copied code names the project and commit it is from,** at the head of its file, and `tools/xtask/ORIGIN.md` lists the tool's. Held by a reader.
- **`cargo xtask doctor --install` puts in place what a checkout needs, and leaves a person's own:** each pinned tool in `target/tools`, and git's use of the hooks of `tools/hooks` where it runs no others, a setting of the repository that its linked worktrees share. Held by `the_checks_run_the_pinned_tool` and `the_hooks_of_a_person_stay`.
- **The push hook refuses what a public repository cannot take back:** a push to `main`, a forced push, and a commit with a trailer that `CONTRIBUTING.md` does not name. Held by `a_push_that_cannot_be_taken_back_is_refused` and `every_other_push_goes_through`.
- **A phrase never said is refused in every tracked file:** each of `tools/xtask/words.toml`, in any case, outside a table headed `| Not said | Said |`, which a page of `docs/spec/` keeps only as §3 of `docs/spec/contexts.md` allows; no single word is on the list. Held by the tests of `tools/xtask/tests/xtask/words.rs`.
- **`land` merges only what its read covers:** from a clean checkout of `main`, whose `.github/CODEOWNERS` it reads, an open pull request against `main`, opened by a code owner who is no bot, or by Dependabot, GitHub's app, and no draft, whose head holds `main`'s commit, and whose newest record in a code owner's comment names its head, or a commit that gives the head's tree once merged with `main`; then a squash at that exact head. `--check` runs the same checks and merges nothing. Held by `a_change_that_holds_is_landed`, `a_change_that_dependabot_opened_is_landed`, `only_a_code_owner_or_dependabot_opens_what_lands`, `a_record_of_the_head_before_main_was_merged_holds`, `a_branch_behind_main_is_refused_until_it_is_updated`, `each_refusal_names_its_fix` and `a_merge_whose_lookup_fails_is_said_merged`.
- **The tool's tests run the built tool,** in a repository that `tools/xtask/tests/xtask/tree.rs` makes, and read what it prints and how it exits. Held by a reader.

## Map

- `tools/xtask/src/`: the tool, a file for each thing it does. `tools/xtask/src/finding.rs` holds the one form.
- `tools/xtask/rules/`: our own rules, which ast-grep runs. `sgconfig.yml`, at the root, names the folder.
- `tools/xtask/planted/`: the planted faults, a folder for each rule under the folder of its language, and under `tools/xtask/planted/python-modules/` for one that reads the package's own modules.
- `tools/xtask/tests/xtask/`: the tool's tests, a file for each behaviour. `tools/xtask/tests/reports/` holds what each tool printed of a fault, and what is to be said of it.
- `tools/xtask/tools.toml`: the pins.
- `tools/replay/`: the referee; its rules are in `conformance/AGENTS.md`.
- `tools/hooks/pre-push`: the push hook. It first runs a clone's own check, where one stands, `hooks/pre-push.local` in the git folder its worktrees share, and refuses the push when that refuses or cannot run.

## To plant a fault

1. Name the folder for the last part of the word that `verify` prints: `typed-failure` for `ast-grep/typed-failure`.
2. Write a file in it that breaks the rule once, and is clean under every other. A rule that reads tests alone needs a file named as a test is. Put the comment `The fault: <what it is>` on the line above the fault; with no such comment, the fault is on line 1. In Rust the file is `tools/xtask/planted/rust/<rule>/main.rs`, built as a program of its own so that no fault hides another, or a file of another name where the rule reads one that is no crate's root, as `tools/xtask/planted/rust/opening-text/part.rs` is.
3. Run `cargo test --package xtask each_planted_fault`. It fails with the planted faults that no check refuses, and the findings that nothing planted.
4. Then break the rule's setting, or take its check out of `members.toml`, and see the test fail. Put both back.

## Language

Owns:

- **check**: a command that a change to a member owes: a section of `members.toml`.
- **rule**: a norm that code is held to. Where a tool holds one, `verify` prints its word in brackets, such as `clippy/unwrap_used`. No list holds the rules; a tool's settings, or a file of `tools/xtask/rules/`, switch one on.
- **planted fault**: a file that breaks one rule and no other, kept to prove that the rule refuses it.
- **pin**: an entry of `tools/xtask/tools.toml`: a tool, its version, and the SHA-256 of its archive for one kind of machine.
- **failed tool**: a check that could not judge.
- **verdict**: what `ci-ok` says of a whole run of CI. A run in which a job judged nothing, and none failed, has none.

Uses **fault** and **finding** as the root hub gives them.

Says **run** of CI, as GitHub Actions does, or of one command of the tool, and **job** and **workflow** of CI alone, here and under `.github/`: never in runs' or releases' sense. Held by a reader.

## Commands

```sh
cargo xtask doctor  # says what the checkout lacks: a pinned tool, or git's use of the push hook
cargo xtask doctor --install  # puts both in place
cargo xtask verify --member crates  # the checks that judge the tool
cargo xtask verify --format json  # each finding as one JSON object, for a program
cargo test --package xtask  # the tool's tests alone
```

`verify` writes each finding to standard output, and to standard error what each check came to. All that a check's tool printed is in `target/xtask/<member>-<check>.log`.

---
name: shipping
description: "How a finished branch reaches `main`: `cargo xtask verify`, the commit and its trailers, the push, the draft pull request, the read and its record, and `cargo xtask land`. Use when a change is ready to push, when a pull request waits to be landed, and when `land` prints a `[land]` refusal."
---

# Shipping

This skill states no rule: each step names the page that holds it. [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) gives the steps of a change and its trailers, [`REVIEW.md`](../../../REVIEW.md) says what a read and its record are, and [`GOVERNANCE.md`](../../../GOVERNANCE.md) says what guards `main` and who merges.

## The steps

1. `cargo xtask verify` exits 0.
2. Commit with the trailers that `CONTRIBUTING.md` names, and read each message back before the push: a tool may add a line that you do not mean.
3. Push, and open the pull request as a draft against `main`, its description from a file.
4. Wait for `ci-ok`. A red job says which step failed and what to read; a run with no verdict runs again.
5. Someone who wrote none of the change reads it, at the depth that `REVIEW.md` names, and leaves its record line as a comment once every finding has its verdict: fixed, declined with its reason, or deferred.
6. Mend each finding that is taken, in a commit of its own, and ask for a `follow-up` of the fixes alone. A fix of a finding of the `follow-up` that is not High asks for no other read: the `follow-up`'s record line names the head that holds it, as `REVIEW.md` says.
7. Once the newest record names the head, mark the pull request ready, and run `cargo xtask land <n> --check` from a clean checkout of `main`: the code that runs is the checkout's own.
8. Whoever `GOVERNANCE.md` says merges runs `cargo xtask land <n>`. It merges by squash at the head it checked, and says the merge's commit as `merged=<commit>` and `main`'s newest run; where the commit cannot be read once it merged, it says `merged-head=<head>` and why on stderr.

## What `land` holds

Its checks, in their order, stand at the head of `tools/xtask/src/land.rs`; the first that fails is the refusal, under the rule `land`, with what to do; a branch that is behind `main` is among them. The rule on `main` holds the rest: `ci-ok` passed, and no thread is open. A record counts only in a code owner's comment. A read of a commit holds for a head that merged `main` into it and changed nothing else; where the merge needed a resolution by hand, the head needs its own read.

## Never

- Never push to `main`, and never rebase or force-push a pushed branch: merge `main` into it. A read names commits.
- Never merge by hand what `land` refuses: its refusal names the move.
- Never run `land` from the change's own branch: it refuses, since the owners and the head it reads must be `main`'s.
- Never edit the title while `ci-ok` runs: the edit starts the run again.

<!-- SPDX-License-Identifier: Apache-2.0 -->
# Porting a behaviour

kinegraph is held to the recorded answers of the engine that it replaces, apart from
the differences that are listed with their reasons (law L14 of
[the foundations](../spec/foundations.md)). Porting carries one behaviour of that
engine across. It carries no code: no name of a module or a function, no private
word and no comment of that engine stands in this repository, and in public text it
is "the engine that kinegraph replaces". That engine is written in Python, and its
habits are not Rust's. This guide is what porting the first behaviours taught:
what a join comes to, an edge's state and a firing's phase, in
`crates/contexts/runs/domain/machine`.

## The order of porting

1. **Start from the page.** Find the sentences of `docs/spec/` that state the
   behaviour, and write the function from them, before reading any code. The pages
   win wherever the two differ.
2. **Then read the engine's code, for its behaviour alone.** List each case that it
   decides, those that it decides by a default, by a caught exception or by a
   comment that says the case cannot happen among them.
3. **Compare the two, case by case.** A case that the two decide otherwise is one of
   three. The page decided otherwise: it is a difference, named in the pull request
   and listed in [`conformance/differences.toml`](../../conformance/differences.toml) once
   a recorded case shows it. The page says nothing: ask for the page to say it, and
   decide nothing in the code. The engine is right: change the ported function.
4. **Name things in the pages' words.** A word of the engine's that the pages do not
   use stays behind, however well it reads.
5. **Make every test bite.** Change each judgment by one line, see a named test fail,
   and say in the pull request which test failed for which change.

## From Python's habits to this repository's

| A habit of Python code | Here |
|---|---|
| a set of named constants, matched with a default | an enum, matched in full with no wildcard arm, so a new case stops the build where it is not handled |
| a case read as a harmless value "defensively", because no caller should send it | a type in which the case is a value of its own, such as `None`, so that the caller says what it does |
| an exception caught and read as false or empty | a `Result`, whose failure the caller acts on as the page says |
| a move from one state to another that a docstring forbids and nothing refuses | a function that refuses the move, with a failure of its own type |
| a boolean that chooses between two ways | an enum of the two ways, since a function here takes no boolean |
| a function that reads the clock, or iterates a hash map | the time as a parameter, and an order that a `Vec` or a `BTreeMap` keeps |
| tests of examples, and properties over generated cases | every combination where the cases are few, and properties with `proptest` where they are many |

## Lessons for whoever ports next

Porting the first behaviours found three kinds of difference, and each is worth
looking for in the next:

- **A defence that the page does not ask for.** A case that should not arrive is
  read as a harmless value, as an edge whose firing has not settled was read as not
  taken. Make the case a value of its own, as an `Option`, and let the caller wait.
- **An error swallowed as false.** A failure is caught and read as a value, as a
  guard that cannot be evaluated was read as false. Hand the failure back in a
  `Result`.
- **A set that leaves a case out.** A list of cases written by hand misses one, as a
  set of the settled phases left out `cancelled`. Match the enum in full, so that the
  compiler names every case.

A difference from the engine that kinegraph replaces is recorded in
[`conformance/differences.toml`](../../conformance/differences.toml) when a recorded
case shows it, and not in this guide.

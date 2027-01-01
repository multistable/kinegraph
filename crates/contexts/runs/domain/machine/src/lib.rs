// SPDX-License-Identifier: Apache-2.0
//! The machine's pure core: [`apply`], the one function that every runner drives (`docs/spec/machine.md` §1); what a node's join comes to, the state of an edge, and how a firing's phase moves, as `docs/spec/foundations.md` §2.2 and §2.3 state them; the keys that it makes (machine §4); and a run's record, worked out after each step (`docs/spec/record.md` §1, §2).
//!
//! An edge that reads a firing has a state once that firing has settled ([`edge_state`]), and a node's join judges once each of its in-edges has one ([`judge`]): by the table of the six joins, from those states alone (law L8). A firing's [`Phase`](runs::Phase) moves only forward ([`move_phase`]), from pending, through running or not, to one settled phase (law L3). Each key is the canonical form of the list of its parts ([`root_tag`], [`firing_key`], [`job_key`], [`attempt_key`], [`timer_key`], [`finish_key`], [`token_id`]), so that two runners that take the same occurrences make the same keys. A step ([`apply`]) takes one occurrence in, fires every node that becomes ready, and ends a run that is then quiet ([`ending`]); it asks for the commands of machine §6 in their order.
//!
//! This build carries out a run of triggers, of transforms, of switches, of waits whose `duration_seconds` are literals, of effects, of mounted processes whose every port closes, and of receives, over edges with no guard: a run ends in the step that leaves it with no timer and no job open, whatever a receive could take, and stays open while it has one. A message gets the first of the seven verdicts of foundations §2.5 that applies, which the step gives back beside its commands; one that a receive admits is a token there and makes a tag, and each node of the receive's region fires under that tag, once for each message, reading each in-edge by the port that it leaves, as foundations §2.1 says. An effect's firing, and a mounted process's, works out its configuration, validates it against its kind's `config`, and asks `run` for its first attempt (machine §5.2); what a worker gave of an attempt is judged against what its kind states, a result against the schema of `main` and a failure against its stated failures and the four that a library or a provider makes (errors §4), a failure that the engine made of an attempt is taken as it stands (machine §2), and an effect's firing then succeeds, fails, or asks `run` for another attempt after its wait (machine §5.3). The work of a mounted process is tried once, and its firing closes, which is no failure: on the port of an emission that arrives and passes, judged by law 5, or on `failed`, with the error of an emission that does not pass, of the attempt, or of its configuration (machine §5.3, §5.4, foundations §2.3); a step that takes an emission asks `cancel` for the work, which is still at it, before anything else. A runner judges what a worker gave before it records it, by [`settled`], which judges as the step does. A violation's `expected` is written by [`violation`] of an unmet keyword and by [`past_the_bound`] of a value's bound, and an error's `details` are held to what its type states in one place ([`details_violated`]). A switch reads its cases' guards in their order, each an expression that gives a boolean or a predicate that its own evaluator reads, and makes active the port of the first that holds, under `first_match`, or of each, under `all_matches`, else its `default_port` or none; it emits `{active_ports}` on each port that it made active, and a guard that cannot be evaluated fails it with `expression.failed` (kinds §2, foundations §2.2). A transform's value and the output are literals with an expression at any position (document §4, §6). Each expression is evaluated by `JSONata` over what its reader reads, built in one place: a node's expression is given the input, each node before it, the step's `now`, the run and its space, and the output the input and each node of the root region; a read that names anything else by its keys is refused at the start, which of a checked graph is a secret's, whole, in the configuration of an effect or a mounted process, since the check refuses every other such read and each read that takes a value whole (document §4, §7 items 14 and 15). An expression that fails fails its transform's, its switch's or its effect's firing with `expression.failed`, and closes a mounted process's on `failed` with it, and the run then fails with `run.unanswered_failure` where nothing answers for it; an output that cannot be worked out fails the run with `run.no_output`. What a checked graph holds beyond that, a node's or an edge's guard, an expression elsewhere, a `value_schema`, an effect's `exhausted: hold`, or the work of a mounted process one of whose ports does not close, is refused once, at the run's start, and whole ([`NotApplied::NotCarriedOut`]); it is a limit of this build. It takes five occurrences, a start, a timer that fired, an attempt that settled, with what was given of it, a failure that the engine made or nothing, an emission, and a message for a receive, and a stop comes with its own change. A value is held to a value's bound before its schema, whatever the schema says, at each point of entry that this build carries out ([`entered`], [`past_the_bound`]): a start's event and input, the configuration of an effect or a mounted process, an attempt's result and its failure, the failure counted as the engine writes it, an emission's payload, a message's, and what the engine works out for a port, a transform's value and a switch's emission; and so is the output, which is no point of entry and is a value too (bounds §1). A transform's value is held to the bound alone, since the checked graph gives no validator of its port's schema, and the object that holds it on `main` is not counted; a trigger's emission is held to nothing, since its event was held at the start; and a wait's emission, `{resumed_at, waited_seconds}`, is validated against no schema.
//!
//! Before a run starts, [`judge_start`] judges its start, from the trigger that [`triggered`] gives, by the steps of starts §2 that this build gives, `workflow`, `event` and `input`, and gives the `started` that it becomes, or the refusal of the first step that refuses it. `apply` takes a `started` whether it was judged so or not, as an occurrence that a runner recorded.
//!
//! After each step, [`record_after`] works out the run's record (runs' [`Record`](runs::record::Record)) from the record before it, the step, and what the runner saw ([`Seen`]); after an attempt is handed out, [`record_handed_out`] works it out from the record before it. Nothing that `apply` calls reads a record, so a record decides nothing that a run does.
//!
//! Everything here takes values and gives values: no clock, no random source and no network (law L1).

mod apply;
mod attempts;
mod end;
mod errors;
mod keys;
mod message;
mod not_applied;
mod phase;
mod ready;
mod record;
mod regions;
mod start;
mod timer;
mod values;

pub use apply::{Step, apply};
pub use attempts::mounted::is_mounted;
pub use attempts::{details_violated, error_violated, settled};
pub use end::ending;
pub use keys::{attempt_key, finish_key, firing_key, job_key, root_tag, timer_key, token_id};
pub use not_applied::{ExpressionField, NotApplied, NotCarriedOut};
pub use phase::{NotForward, move_phase};
pub use ready::edge::{EdgeState, ErrorEdge, Port, edge_state};
pub use ready::join::{Judgment, judge};
pub use record::{Seen, record_after, record_at_start, record_handed_out};
pub use start::judging::{NoTrigger, judge_start, triggered};
pub use values::violation::{entered, past_the_bound, violated, violation};

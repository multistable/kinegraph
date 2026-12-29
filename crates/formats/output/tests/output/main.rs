// SPDX-License-Identifier: Apache-2.0
//! The published language against what it must agree with: the map of the workspace, the committed files, the pages' examples, and the faults that its schemas refuse.

extern crate graphs as kinegraph_graphs;
extern crate rehearsals as kinegraph_rehearsals;
extern crate releases as kinegraph_releases;
extern crate runs as kinegraph_runs;

mod classes;
/// The calls that a client makes of runs, against their schemas.
mod client {
    mod calls;
}
#[cfg(test)]
#[path = "../../../runs/tests/runs/client/values.rs"]
mod client_values;
#[path = "../../../access/tests/access/connection_texts.rs"]
mod connection_texts;
mod contexts;
mod deployment;
/// What `describe` gives, and the listing, against command line §7.
#[cfg(test)]
mod described {
    mod leaves;
    mod listing;
    mod results;
    mod senses;
}
/// `doctor`'s checks, against command line §8.
#[cfg(test)]
mod doctor {
    pub(crate) mod checks;
}
mod files;
#[path = "../../../graphs/tests/graphs/instants/texts.rs"]
mod instant_texts;
mod malformed;
/// The line, the codes of its refusals, the program's own reasons and the events of a leaf that stays (command line §1, §2, §4, §5).
#[cfg(test)]
mod line {
    pub(crate) mod aids;
    mod codes;
    mod events;
    mod later;
    mod lines;
    mod project;
    pub(crate) mod readers;
    mod reasons;
    mod refusals;
    mod stores;
    mod texts;
}
#[path = "../../../graphs/tests/graphs/name_texts.rs"]
mod name_texts;
/// The names of graphs and the text of a label against the schemas that state them.
mod names {
    mod label_texts;
    mod patterns;
}
/// How each reader of the formats reads a whole number written with a zero fraction (types §2.6).
mod numbers {
    mod least_and_most;
    mod whole;
}
mod pages;
#[path = "../../../runs/tests/runs/worker/planting.rs"]
mod planting;
mod problem_reads;
/// Every file of a protocol, against what a reader of a later build reads past, every file of a reply, against the words and the cases of a later build, a later change of `deploy`'s reply, against what its page says it holds, and the worker's bodies and the replies of `beat` and `settle`, against what their readers take.
#[cfg(test)]
mod protocols {
    mod bodies;
    mod later;
    mod later_change;
    mod read_past;
    mod replies;
    mod worker_schema;
}
#[cfg(test)]
mod problems;
mod reasons;
/// A run's record against the schema of its parts, and the cases of its sums in each file that holds a run.
mod record {
    mod cases;
    mod parts;
}
#[cfg(test)]
#[path = "../../../runs/tests/runs/shown/record_values.rs"]
mod record_values;
#[cfg(test)]
#[path = "../../../releases/tests/releases/refusals.rs"]
mod refusals;
mod refused;
/// A scenario, what a rehearsal gives and a scenario's refusal against their schemas.
mod rehearsal {
    mod schemas;
}
#[cfg(test)]
#[path = "../../../rehearsals/tests/rehearsals/rehearsal_values.rs"]
mod rehearsal_values;
mod schemas;
#[path = "../../../access/tests/access/space_texts.rs"]
mod space_texts;
#[path = "../../../access/tests/access/tables.rs"]
mod tables;
#[cfg(test)]
#[path = "../../../graphs/tests/graphs/values.rs"]
mod values;
#[cfg(test)]
#[path = "../../../graphs/tests/graphs/version_texts.rs"]
mod version_texts;
mod whoami;
mod worker;
#[cfg(test)]
#[path = "../../../runs/tests/runs/worker/values.rs"]
mod worker_values;
mod written;

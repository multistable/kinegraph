// SPDX-License-Identifier: Apache-2.0
//! The published language of rehearsals against the scenario page: what a scenario, what a rehearsal gives and a scenario's refusal write, and what a scenario is read as.

extern crate runs as kinegraph_runs;

#[cfg(test)]
mod read;
#[cfg(test)]
#[path = "../../../runs/tests/runs/shown/record_values.rs"]
#[expect(
    dead_code,
    reason = "the values are shared; the rehearsals' tests read the records among them, which hold no message"
)]
mod record_values;
#[cfg(test)]
mod rehearsal_values;
mod written;

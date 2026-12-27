// SPDX-License-Identifier: Apache-2.0
//! The published language of releases against its pages: what the bodies and the replies of `deploy`, `workflows` and `revision` write, and what their schemas take; what a server reads of a body of `deploy`, and of labels, a run's or a deployment's; and what the refusal of a deployment writes.

mod labels;
mod read;
#[cfg(test)]
mod refusals;
mod schemas;
#[cfg(test)]
mod values;
mod written;

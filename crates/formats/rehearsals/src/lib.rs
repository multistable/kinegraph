// SPDX-License-Identifier: Apache-2.0
//! The published language of rehearsals: a [`Scenario`], the file with which a workflow is rehearsed, what a rehearsal gives ([`Rehearsed`]) with what each arrival is answered ([`ArrivalReply`]) and each [`Difference`] that it finds, and the refusal of a scenario that does not fit its document ([`ScenarioRefusal`]) (`docs/spec/scenario.md`).
//!
//! A scenario is a file that a person writes and a rehearsal reads, like a document: its type states the page's whole file, §1 to §3 and §5, each object exact, so that its schema takes what the page allows and nothing else. A rehearsal reads a scenario with a reader of its own, which holds the scenario's value to its schema and then reads it by these types, and says where a scenario does not fit (§6); a scenario that uses what a build does not carry out yet is that build's to answer, and is no refusal. A scenario's types are read as well as written; what a rehearsal gives and a refusal are written, never read here.
//!
//! What a rehearsal gives, and a scenario's refusal, hold what this build writes: each other case is added with what first writes it, and each type says which.
//!
//! A run's record, its status, a start's refusal, a message's reply, a failure, a violation, an instant and a tag are the types of `crates/formats/runs`; a node's id, a port and a finding are those of `crates/formats/graphs`; and a space's name is `crates/formats/access`'s. They are named nowhere else.
//!
//! # Examples
//!
//! ```
//! use kinegraph_rehearsals::{Expect, ExpectedToken, Scenario, ScenarioName};
//!
//! let scenario = Scenario {
//!     scenario: graphs::One,
//!     name: ScenarioName("an order is refunded".to_owned()),
//!     description: None,
//!     document: "../returns.json".to_owned(),
//!     space: None,
//!     at: None,
//!     trigger: None,
//!     event: None,
//!     stand_ins: None,
//!     arrivals: None,
//!     expect: Some(Expect {
//!         status: Some(runs::Status::Completed),
//!         tokens: Some(vec![ExpectedToken {
//!             node: graphs::Name("refund".to_owned()),
//!             port: None,
//!             holds: None,
//!         }]),
//!         receipts: None,
//!     }),
//! };
//! assert_eq!(
//!     serde_json::to_value(&scenario)?,
//!     serde_json::json!({
//!         "scenario": 1,
//!         "name": "an order is refunded",
//!         "document": "../returns.json",
//!         "expect": {"status": "completed", "tokens": [{"node": "refund"}]}
//!     })
//! );
//! # Ok::<(), serde_json::Error>(())
//! ```

mod arrival;
mod refusal;
mod rehearsed;
mod scenario;

pub use arrival::{ApprovalAnswer, Arrival, ArrivedAnswer, HoldAnswer, Message, Stop};
pub use refusal::{ScenarioRefusal, Unfit};
pub use rehearsed::{ArrivalReply, Difference, FoundToken, Rehearsed};
pub use scenario::{
    Answer, Emission, Expect, ExpectedReceipt, ExpectedToken, Scenario, ScenarioName, StandIn,
};

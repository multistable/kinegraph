// SPDX-License-Identifier: Apache-2.0
//! The events that `dev` makes of what it met, each within an event's bound (project §5, command line §10).
//!
//! `checked` holds `document_refused`'s count and as many of its findings as the line of that refusal holds, and `refused` the `error` and the `fix` of the line of its refusal, each as the one function that makes that line bounds it. `deployed` past the bound holds `counts` in place of `changes`, as `releases deploy` cuts a deployment, and `read`, the invocation that reads it whole. A `said` event past the bound holds as many of the line's first characters as let it fit, with `text_cut`, and no ellipsis, since `dev` keeps no line.

use std::num::NonZeroU32;

use cli_client::Met;
use cli_runtime::Place;
use output::{
    CheckedEvent, Deployed, DeployedEvent, DocumentRefused, Event, LeafDescription, NextAction,
    PROGRAM, ProgramRefusal, Refused, RefusedEvent, Said, SaidEvent, SaidStream, Unwritten,
    WorkerEvent,
};
use serde_json::{Map, Value};

use crate::lines::Line;

/// What makes `dev`'s events: its description, by which a refusal's line is made and which states `untrusted`, and the arguments that it was given.
pub(crate) struct Making<'m> {
    /// `dev`'s description.
    pub(crate) description: &'m LeafDescription,
    /// The arguments that it was given.
    pub(crate) args: &'m Map<String, Value>,
}

/// Returns whether `event` is within an event's bound.
fn fits(event: &Event) -> bool {
    !matches!(event.text(), Err(Unwritten::PastBound { .. }))
}

impl Making<'_> {
    /// Returns whether `dev`'s events hold `untrusted`, as its description states.
    pub(crate) fn untrusted(&self) -> bool {
        self.description.leaf().untrusted
    }

    /// Returns `checked` of a check that found nothing.
    pub(crate) fn nothing_found(&self) -> Event {
        Event::Checked(CheckedEvent {
            untrusted: self.untrusted(),
            found: DocumentRefused {
                count: 0,
                findings: Vec::new(),
            },
        })
    }

    /// Returns `checked` of `found`, the findings of `document_refused`, as many of them as its line holds.
    pub(crate) fn found(&self, found: &DocumentRefused) -> Event {
        let refusal = ProgramRefusal::DocumentRefused(found.clone());
        let kept = (cli_runtime::refusal_line(self.description, self.args, &refusal).ok())
            .and_then(|line| match line.said() {
                Said::Refusal(refused) => {
                    let findings = refused.error.details.get("findings")?.as_array()?;
                    Some(findings.len())
                }
                Said::Result(_) => None,
            })
            .unwrap_or(0);
        Event::Checked(CheckedEvent {
            untrusted: self.untrusted(),
            found: DocumentRefused {
                count: found.count,
                findings: found.findings.iter().take(kept).cloned().collect(),
            },
        })
    }

    /// Returns `refused` of `met`, with the `error` and the `fix` that the line of that refusal holds; none where no reason names it.
    pub(crate) fn refused(&self, met: &Met) -> Option<Event> {
        let line = match met {
            Met::Program(refusal) => {
                cli_runtime::refusal_line(self.description, self.args, refusal)
            }
            Met::Problem(problem) => cli_runtime::refused_line(
                self.description,
                Some(self.args),
                &Place::default(),
                Refused::from(problem),
            ),
            Met::Unnamed(_) => return None,
        };
        let Said::Refusal(refused) = line.ok()?.said().clone() else {
            return None;
        };
        Some(Event::Refused(RefusedEvent {
            untrusted: self.untrusted(),
            error: refused.error,
            fix: refused.fix,
        }))
    }

    /// Returns `deployed` of the deployment `number`, which `reply` states, whose changes are cut to their counts, with the invocation that reads it whole, `asking` the words that ask `dev`'s server and its space, where they would take it past an event's bound.
    pub(crate) fn deployed(&self, number: NonZeroU32, reply: &Value, asking: &str) -> Event {
        let changes = (reply.get("changes").and_then(Value::as_array)).map_or_default(Clone::clone);
        let made = |deployed| {
            Event::Deployed(DeployedEvent {
                untrusted: self.untrusted(),
                number,
                deployed,
            })
        };
        let whole = made(Deployed::Changes(changes));
        if fits(&whole) {
            return whole;
        }
        let read = NextAction {
            command: format!(
                "{PROGRAM} {} {number}{asking}",
                cli_releases::Leaf::Deployment.path()
            ),
            description: "Read the deployment that it made.".to_owned(),
        };
        made(Deployed::Cut {
            counts: cli_releases::counted(reply),
            read,
        })
    }

    /// Returns `worker` of the program at `worker`'s place, which ended with `status`, where it has one.
    pub(crate) fn worker(&self, worker: NonZeroU32, status: Option<u32>) -> Event {
        Event::Worker(WorkerEvent {
            untrusted: self.untrusted(),
            worker,
            status,
        })
    }

    /// Returns `said` of `line`, which the program at `worker`'s place wrote on `stream`: read as UTF-8 with U+FFFD for what is not, and, where the event that held it whole would be past an event's bound, as many of its first characters as let the event fit, with `text_cut`.
    pub(crate) fn said(&self, worker: NonZeroU32, stream: SaidStream, line: &Line) -> Event {
        let text = String::from_utf8_lossy(&line.bytes);
        let made = |text: &str, text_cut| {
            Event::Said(SaidEvent {
                untrusted: self.untrusted(),
                worker,
                stream,
                text: text.to_owned(),
                text_cut,
            })
        };
        if !line.past {
            let whole = made(&text, false);
            if fits(&whole) {
                return whole;
            }
        }
        let ends: Vec<usize> = (text.char_indices().map(|(at, _)| at))
            .chain([text.len()])
            .collect();
        let first = |count: usize| {
            text.get(..ends.get(count).copied().unwrap_or(0))
                .unwrap_or_default()
        };
        let (mut fitting, mut past) = (0, ends.len());
        while past - fitting > 1 {
            let middle = fitting + (past - fitting) / 2;
            if fits(&made(first(middle), true)) {
                fitting = middle;
            } else {
                past = middle;
            }
        }
        made(first(fitting), true)
    }

    /// Returns `heartbeat`.
    pub(crate) fn heartbeat(&self) -> Event {
        Event::Heartbeat(output::Heartbeat {
            untrusted: self.untrusted(),
        })
    }
}

// SPDX-License-Identifier: Apache-2.0
//! The kinds that this build checks, each with what its configuration takes and the ports that
//! it gives a node (kinds §2, §4, §7, §9), and the name of each kind that it does not check. A
//! kind with a namespace is checked by its manifest, which a project's lock file holds.

use std::num::NonZeroU32;

use graphs::{KindName, KindVersion, Name};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Form, NO_EXPRESSION, Object, expression};
use crate::graph::{Case, Choice, DurationSeconds, Mode, Shape, Transform, Trigger, Wait};

/// A node's ports, each once, with where a finding of it points.
pub(crate) type Ports = Vec<(Name, Pointer)>;

/// A kind that this build checks: four of kinegraph's own, each at version `1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Core {
    /// `on_start`, the trigger that takes a start by the workflow's name (kinds §7).
    OnStart,
    /// `transform`, a value worked out from what came before (kinds §2).
    Transform,
    /// `switch`, a choice by cases (kinds §2).
    Switch,
    /// `wait`, a wait for a time (kinds §4).
    Wait,
}

/// What a node's kind is to this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carried {
    /// A kind of kinegraph's own that it checks.
    Core(Core),
    /// A kind of kinegraph's own that it does not check.
    Unchecked,
    /// A kind with a namespace, which the lock file answers for by its manifest (document §2).
    Manifested,
}

/// A node's kind that this build checked the node by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Checked {
    /// One of kinegraph's own.
    Core(Core),
    /// An effect, by its manifest in the lock file (manifest §1).
    Effect,
}

impl Checked {
    /// Returns whether a node of the kind is a trigger, from which a run starts (kinds §7).
    pub(crate) fn trigger(self) -> bool {
        match self {
            Self::Core(Core::OnStart) => true,
            Self::Core(Core::Transform | Core::Switch | Core::Wait) | Self::Effect => false,
        }
    }
}

/// kinegraph's own kinds that this build does not check (kinds §1, starts §4, pack §1, agent).
const UNCHECKED: [&str; 14] = [
    "if_else",
    "map",
    "collect",
    "emit",
    "receive",
    "call",
    "approval",
    "on_call",
    "on_webhook",
    "placeholder",
    "http_request",
    "webhook",
    "llm",
    "agent",
];

/// The longest a wait may last, in seconds: 30 days (kinds §4).
const LONGEST_WAIT: f64 = 2_592_000.0;

/// Returns what the kind of `name`, at `version`, is to this build; none where kinegraph
/// carries no such kind: one with no namespace that is not of its own, at version `1`. Whether
/// the lock file holds the manifest of a kind with a namespace is not asked here.
pub(crate) fn carried(name: &KindName, version: &KindVersion) -> Option<Carried> {
    if !name.is_own() {
        return Some(Carried::Manifested);
    }
    if version.0 != "1" {
        return None;
    }
    let core = match name.0.as_str() {
        "on_start" => Some(Core::OnStart),
        "transform" => Some(Core::Transform),
        "switch" => Some(Core::Switch),
        "wait" => Some(Core::Wait),
        _ => None,
    };
    match core {
        Some(core) => Some(Carried::Core(core)),
        None => UNCHECKED
            .contains(&name.0.as_str())
            .then_some(Carried::Unchecked),
    }
}

impl Core {
    /// Returns the kind's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::OnStart => "on_start",
            Self::Transform => "transform",
            Self::Switch => "switch",
            Self::Wait => "wait",
        }
    }

    /// Returns how a node of the kind does its work, with what the machine reads of it, from
    /// `with`, its configuration as the check judged it: none where it lacks what the shape
    /// holds, which the check has refused.
    pub(crate) fn shape(self, with: &Map<String, Value>) -> Option<Shape> {
        let schema = |field: &str| with.get(field).and_then(Value::as_object).cloned();
        match self {
            Self::OnStart => Some(Shape::Trigger(Trigger {
                event_schema: schema("event_schema"),
                input_mapping: with.get("input_mapping").cloned(),
            })),
            Self::Transform => Some(Shape::Transform(Transform {
                value: with.get("value")?.clone(),
                value_schema: schema("value_schema"),
            })),
            Self::Switch => choice(with).map(Shape::Choice),
            Self::Wait => Some(Shape::Wait(Wait {
                duration_seconds: duration(with.get("duration_seconds")?)?,
            })),
        }
    }

    /// Judges `with`, a node's configuration at `at`, as the kind takes it, and returns the
    /// node's ports, each once, with where a finding of it points: of a switch, at the first
    /// case or the default that names it, in the order written; of the others, `main`, at the
    /// node. None where a port's name is refused, or the configuration is no object, so that
    /// no edge is judged by ports half read. `with` is an empty object where the node writes
    /// none, at the node.
    pub(crate) fn configuration(
        self,
        findings: &mut Findings,
        at: &Pointer,
        with: &Value,
    ) -> Option<Ports> {
        let what = Object::Configuration(self.name());
        let main = Some(vec![(Name("main".to_owned()), at.clone())]);
        let takes: &[&str] = match self {
            Self::OnStart => &["event_schema", "input_mapping"],
            Self::Transform => &["value", "value_schema"],
            Self::Switch => &["cases", "default_port", "mode"],
            Self::Wait => &["duration_seconds", "until"],
        };
        let object = findings.object(at, with, what, takes)?;
        match self {
            Self::OnStart => {
                if let Some(schema) = object.get("event_schema") {
                    findings.schema(&at.key("event_schema"), schema);
                }
                main
            }
            Self::Transform => {
                findings.required(at, object, what, "value");
                if let Some(schema) = object.get("value_schema") {
                    findings.schema(&at.key("value_schema"), schema);
                }
                main
            }
            Self::Switch => switch(findings, at, object),
            Self::Wait => {
                wait(findings, at, object);
                main
            }
        }
    }
}

/// Returns what a switch, configured with `with`, chooses by: its cases in their order, its
/// default port, and its mode, `first_match` where it leaves it out (kinds §2).
fn choice(with: &Map<String, Value>) -> Option<Choice> {
    let cases = with.get("cases")?.as_array()?;
    let cases = cases
        .iter()
        .map(|case| {
            let port = case.get("port")?.as_str()?;
            Some(Case {
                port: Name(port.to_owned()),
                when: case.get("when")?.clone(),
            })
        })
        .collect::<Option<_>>()?;
    let default_port = match with.get("default_port") {
        Some(port) => Some(Name(port.as_str()?.to_owned())),
        None => None,
    };
    let mode = match with.get("mode").map(Value::as_str) {
        None | Some(Some("first_match")) => Mode::FirstMatch,
        Some(Some("all_matches")) => Mode::AllMatches,
        Some(_) => return None,
    };
    Some(Choice {
        cases,
        default_port,
        mode,
    })
}

/// Returns how long a wait lasts, as `value`, its `duration_seconds`, says: a literal's seconds,
/// or the expression as written; none where it is neither a length within the bounds nor an
/// expression, which the check has refused (kinds §4).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number from 1 to 2,592,000 is a u32 exactly"
)]
fn duration(value: &Value) -> Option<DurationSeconds> {
    match expression(value) {
        Form::Literal => {
            let seconds = value.as_f64().filter(|seconds| within(*seconds))?;
            NonZeroU32::new(seconds as u32).map(DurationSeconds::Literal)
        }
        Form::Expression => Some(DurationSeconds::Expression(value.clone())),
        Form::NoExpression => None,
    }
}

/// Returns whether `seconds` is a wait's length: a whole number from 1 to 2,592,000 (kinds §4).
fn within(seconds: f64) -> bool {
    seconds.fract() == 0.0 && (1.0..=LONGEST_WAIT).contains(&seconds)
}

/// Judges a switch's configuration, and returns its ports: each case's, then the default where
/// no case names it; none where `cases` is left out, empty or no list, or a case or a port is
/// refused, whatever the default names.
fn switch(findings: &mut Findings, at: &Pointer, object: &Map<String, Value>) -> Option<Ports> {
    let what = Object::Configuration("switch");
    let modes = [("first_match", ()), ("all_matches", ())];
    findings.one_of(at, object, "mode", &modes);
    let mut ports: Ports = Vec::new();
    let mut whole = true;
    let cases = findings.required(at, object, what, "cases");
    if cases.is_none() {
        whole = false;
    }
    if let Some(cases) = cases {
        let listed = at.key("cases");
        match cases.as_array() {
            Some(cases) if cases.is_empty() => {
                let message = "A switch has at least one case, and this list holds none.";
                findings.add(listed, message.to_owned());
                whole = false;
            }
            Some(cases) => {
                for (index, case) in cases.iter().enumerate() {
                    let at = listed.index(index);
                    let Some(case) = findings.object(&at, case, Object::Case, &["port", "when"])
                    else {
                        whole = false;
                        continue;
                    };
                    findings.required(&at, case, Object::Case, "when");
                    let port = findings.required(&at, case, Object::Case, "port");
                    let at = at.key("port");
                    let Some(port) = port.and_then(|port| findings.name(&at, port)) else {
                        whole = false;
                        continue;
                    };
                    if ports.iter().any(|(named, _)| *named == port) {
                        let quoted = Value::from(port.0.as_str());
                        let message = format!(
                            "Another case names the port {quoted}, and each case names a port \
                             of its own."
                        );
                        findings.add(at, message);
                    } else {
                        ports.push((port, at));
                    }
                }
            }
            None => {
                let message = "A switch's cases are a list, and this value is not one.";
                findings.add(listed, message.to_owned());
                whole = false;
            }
        }
    }
    if let Some(default) = object.get("default_port") {
        let at = at.key("default_port");
        match findings.name(&at, default) {
            Some(port) if ports.iter().any(|(named, _)| *named == port) => {}
            Some(port) => ports.push((port, at)),
            None => whole = false,
        }
    }
    whole.then_some(ports)
}

/// Judges a wait's configuration: exactly one of its two fields, and a literal length of time
/// within its bounds (kinds §4, §9).
fn wait(findings: &mut Findings, at: &Pointer, object: &Map<String, Value>) {
    let (duration, until) = (object.get("duration_seconds"), object.get("until"));
    match (duration, until) {
        (Some(_), Some(_)) => {
            let message = "A wait states one of \"duration_seconds\" and \"until\", and this one \
                           states both.";
            findings.add(at.clone(), message.to_owned());
        }
        (None, None) => {
            let message = "A wait states one of \"duration_seconds\" and \"until\", and this one \
                           states neither.";
            findings.add(at.clone(), message.to_owned());
        }
        (Some(_), None) | (None, Some(_)) => {}
    }
    if until.is_some() {
        let message = "This build does not check \"until\".";
        findings.add(at.key("until"), message.to_owned());
    }
    let Some(duration) = duration else {
        return;
    };
    match expression(duration) {
        Form::Literal => {}
        Form::Expression => return,
        Form::NoExpression => {
            findings.add(at.key("duration_seconds"), NO_EXPRESSION.to_owned());
            return;
        }
    }
    if !duration.as_f64().is_some_and(within) {
        let message = "A wait lasts a whole number of seconds from 1 to 2,592,000, and this value \
                       is not one.";
        findings.add(at.key("duration_seconds"), message.to_owned());
    }
}

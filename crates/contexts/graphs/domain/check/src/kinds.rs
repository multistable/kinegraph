// SPDX-License-Identifier: Apache-2.0
//! The kinds that this build checks, each with what its configuration takes and the ports that
//! it gives a node (kinds §2, §4, §7, §9), and the name of each kind that it does not check. A
//! kind with a namespace is checked by its manifest, which a project's lock file holds.

use std::num::NonZeroU32;

use graphs::bounds::{LEAST_WAIT_SECONDS, MOST_WAIT_SECONDS};
use graphs::{KindName, KindVersion, Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::attempts::{whole, whole_refused};
use crate::findings::{Findings, Object, Refused};
use crate::forms::{self, Form, NO_EXPRESSION, form, grouped, guard, optional, path_text};
use crate::graph::{Case, Choice, DurationSeconds, Mode, Shape, Transform, Trigger, Wait};
use crate::read::{self, Reading, Schema};

/// A node's ports, each once, with where a finding of it points.
pub(crate) type Ports = Vec<(Name, Pointer)>;

/// What the judgment of a node's configuration gives: its ports, where each was read, and its
/// shape, where every field that the shape holds was taken.
#[derive(Debug)]
pub(crate) struct Judged {
    /// The node's ports, each once, with where a finding of it points; none where a port's name
    /// is refused, or the configuration is no object, so that no edge is judged by ports half
    /// read.
    pub(crate) ports: Option<Ports>,
    /// The node's shape, with what the machine reads of its work; none where a field that it
    /// holds was refused.
    pub(crate) shape: Option<Shape>,
}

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

    /// Judges `with`, a node's configuration at `at`, as the kind takes it, and returns the
    /// node's ports, each once, with where a finding of it points, and its shape, each as it was
    /// judged: of a switch, the ports at the first case or the default that names each, in the
    /// order written; of the others, `main`, at the node; and then `error`, at the node, which
    /// every node that settles once has (foundations §2.3). `with` is an empty object where the node writes
    /// none, at the node.
    pub(crate) fn configuration(
        self,
        findings: &mut Findings,
        at: &Pointer,
        with: &Value,
    ) -> Judged {
        let what = Object::Configuration(self.name());
        let takes: &[&str] = match self {
            Self::OnStart => &["event_schema", "input_mapping"],
            Self::Transform => &["value", "value_schema"],
            Self::Switch => &["cases", "default_port", "mode"],
            Self::Wait => &["duration_seconds", "until"],
        };
        let Ok(object) = findings.object(at, with, what, takes) else {
            return Judged {
                ports: None,
                shape: None,
            };
        };
        let shape = match self {
            Self::OnStart => {
                let event_schema = optional(findings, at, object, "event_schema", event_schema);
                let input_mapping = optional(findings, at, object, "input_mapping", forms::value);
                event_schema
                    .ok()
                    .zip(input_mapping.ok())
                    .map(|(event_schema, input_mapping)| {
                        Shape::Trigger(Trigger {
                            event_schema,
                            input_mapping,
                        })
                    })
            }
            Self::Transform => {
                let value = findings.required(at, object, what, "value").ok();
                let value =
                    value.and_then(|value| forms::value(findings, &at.key("value"), value).ok());
                let value_schema = optional(findings, at, object, "value_schema", value_schema);
                value.zip(value_schema.ok()).map(|(value, value_schema)| {
                    Shape::Transform(Transform {
                        value,
                        value_schema,
                    })
                })
            }
            Self::Switch => {
                let Judged { ports, shape } = switch(findings, at, object);
                return Judged {
                    ports: ports.map(|ports| failing(ports, at)),
                    shape,
                };
            }
            Self::Wait => wait(findings, at, object)
                .map(|duration_seconds| Shape::Wait(Wait { duration_seconds })),
        };
        let ports = Some(failing(vec![(Name::main(), at.clone())], at));
        Judged { ports, shape }
    }
}

/// Returns a trigger's `event_schema`, `value` at `at`: a schema that the validator reads, with
/// its validator.
fn event_schema(findings: &mut Findings, at: &Pointer, value: &Value) -> Result<Schema, Refused> {
    let schema = forms::schema(findings, at, value)?;
    read::schema(findings, at, &schema, Reading::Event)
}

/// Returns a transform's `value_schema`, `value` at `at`: a schema that the validator reads,
/// as written. A run does not hold a value to it in this build, so its validator is not kept.
fn value_schema(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Map<String, Value>, Refused> {
    let schema = forms::schema(findings, at, value)?;
    read::schema(findings, at, &schema, Reading::Value).map(|_| schema)
}

/// Returns `ports`, a node's own, at `at`, with the port `error` after them.
fn failing(mut ports: Ports, at: &Pointer) -> Ports {
    ports.push((Name::error(), at.clone()));
    ports
}

/// Adds a finding at `at` where `port`, which a switch's case or `default_port` names, is
/// `error`, which neither names (kinds §2); returns whether it is.
fn names_error(findings: &mut Findings, at: &Pointer, port: &Name) -> bool {
    let error = *port == Name::error();
    if error {
        let message = "Neither a case nor \"default_port\" names the port \"error\", which a \
                       node that settles once has.";
        findings.add(at.clone(), Rule::PortReserved, message.to_owned());
    }
    error
}

/// Judges a switch's configuration, and returns its ports and what it chooses by: its ports, each
/// case's, then the default where no case names it, none where `cases` is left out, empty or no
/// list, or a case or a port is refused, or names `error`, whatever the default names; and its cases in their
/// order, its default port and its mode, `first_match` where it leaves it out, where each was
/// taken (kinds §2).
fn switch(findings: &mut Findings, at: &Pointer, object: &Map<String, Value>) -> Judged {
    let what = Object::Configuration("switch");
    let modes = [
        ("first_match", Mode::FirstMatch),
        ("all_matches", Mode::AllMatches),
    ];
    let mode = match object.get("mode") {
        Some(_) => findings.one_of(at, object, "mode", &modes).ok().flatten(),
        None => Some(Mode::FirstMatch),
    };
    let listed = findings.required(at, object, what, "cases").ok();
    let (mut ports, cases) = match listed {
        Some(listed) => self::cases(findings, &at.key("cases"), listed),
        None => (None, None),
    };
    let mut default_port = Some(None);
    if let Some(default) = object.get("default_port") {
        let at = at.key("default_port");
        if let Some(port) = findings
            .name(&at, default)
            .ok()
            .filter(|port| !names_error(findings, &at, port))
        {
            if let Some(ports) = ports.as_mut()
                && ports.iter().all(|(named, _)| *named != port)
            {
                ports.push((port.clone(), at));
            }
            default_port = Some(Some(port));
        } else {
            ports = None;
            default_port = None;
        }
    }
    let shape = cases
        .zip(default_port)
        .zip(mode)
        .map(|((cases, default_port), mode)| {
            Shape::Choice(Choice {
                cases,
                default_port,
                mode,
            })
        });
    Judged { ports, shape }
}

/// Judges a switch's `cases`, `listed` at `at`, and returns the port of each case, in order, with
/// where a finding of it points, none where the list is empty or no list, or a case or its port
/// is refused; and the cases, each with its guard, where each was taken.
fn cases(
    findings: &mut Findings,
    at: &Pointer,
    listed: &Value,
) -> (Option<Ports>, Option<Vec<Case>>) {
    let Some(listed) = listed.as_array() else {
        let message = "A switch's cases are a list, and this value is not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return (None, None);
    };
    if listed.is_empty() {
        let message = "A switch has at least one case, and this list holds none.";
        findings.add(at.clone(), Rule::OutOfBounds, message.to_owned());
        return (None, None);
    }
    let mut ports: Ports = Vec::new();
    let mut whole = true;
    let mut cases = Some(Vec::new());
    for (index, case) in listed.iter().enumerate() {
        let at = at.index(index);
        let Ok(case) = findings.object(&at, case, Object::Case, &["port", "when"]) else {
            whole = false;
            cases = None;
            continue;
        };
        let when = findings.required(&at, case, Object::Case, "when").ok();
        let when = when.and_then(|when| guard(findings, &at.key("when"), when).ok());
        let port = findings.required(&at, case, Object::Case, "port").ok();
        let at = at.key("port");
        let port = port.and_then(|port| findings.name(&at, port).ok());
        let Some(port) = port.filter(|port| !names_error(findings, &at, port)) else {
            whole = false;
            cases = None;
            continue;
        };
        if ports.iter().any(|(named, _)| *named == port) {
            let quoted = Value::from(port.0.as_str());
            let message = format!(
                "Another case names the port {quoted}, and each case names a port of its own."
            );
            findings.add(at, Rule::StatedTwice, message);
            cases = None;
            continue;
        }
        ports.push((port.clone(), at));
        match (when, cases.as_mut()) {
            (Some(when), Some(cases)) => cases.push(Case { port, when }),
            (None, _) => cases = None,
            (Some(_), None) => {}
        }
    }
    (whole.then_some(ports), cases)
}

/// Judges a wait's configuration: exactly one of its two fields, and a literal length of time
/// within its bounds (kinds §4, §9). Returns how long the wait lasts, as `duration_seconds`
/// says: a literal's seconds, or the expression, parsed; none where it is refused, or the wait
/// states `until`, which this build does not check.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number from `LEAST_WAIT_SECONDS` to `MOST_WAIT_SECONDS` is a u32 exactly"
)]
fn wait(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
) -> Option<DurationSeconds> {
    let (duration, until) = (object.get("duration_seconds"), object.get("until"));
    match (duration, until) {
        (Some(_), Some(_)) => {
            let message = "A wait states one of \"duration_seconds\" and \"until\", and this one \
                           states both.";
            findings.add(at.clone(), Rule::BothStated, message.to_owned());
        }
        (None, None) => {
            let message = "A wait states one of \"duration_seconds\" and \"until\", and this one \
                           states neither.";
            findings.add(at.clone(), Rule::FieldNotStated, message.to_owned());
        }
        (Some(_), None) | (None, Some(_)) => {}
    }
    if until.is_some() {
        let message = "This build does not check \"until\".";
        findings.add(at.key("until"), Rule::NotChecked, message.to_owned());
    }
    let duration = duration?;
    let at = at.key("duration_seconds");
    let seconds = match form(duration) {
        Form::Expression => {
            let text = duration.get("$expr").and_then(Value::as_str)?;
            let expression = forms::expression(findings, &at, text).ok()?;
            return until
                .is_none()
                .then_some(DurationSeconds::Expression(expression));
        }
        Form::NoExpression => {
            findings.add(at, Rule::WrongForm, NO_EXPRESSION.to_owned());
            return None;
        }
        Form::Literal => (duration.as_f64()).filter(|_| {
            whole(
                duration,
                f64::from(LEAST_WAIT_SECONDS),
                f64::from(MOST_WAIT_SECONDS),
            )
        }),
    };
    let Some(seconds) = seconds else {
        let meant = duration.as_str().and_then(path_text);
        let rule = if meant.is_some() {
            Rule::PathAsText
        } else {
            whole_refused(duration)
        };
        let message = meant.unwrap_or_else(|| {
            format!(
                "A wait lasts a whole number of seconds from {} to {}, and this value is not one.",
                grouped(LEAST_WAIT_SECONDS),
                grouped(MOST_WAIT_SECONDS)
            )
        });
        findings.add(at, rule, message);
        return None;
    };
    let seconds = NonZeroU32::new(seconds as u32)?;
    until.is_none().then_some(DurationSeconds::Literal(seconds))
}

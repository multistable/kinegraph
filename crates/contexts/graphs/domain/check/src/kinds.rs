// SPDX-License-Identifier: Apache-2.0
//! The kinds that this build checks, each with the ports that its configuration gives a node
//! (kinds §2, §4, §7, §9), and the name of each kind that it does not check.

use graphs::Name;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Object};
use crate::graph::Shape;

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
    /// A kind that it checks.
    Core(Core),
    /// A kind of kinegraph's own that it does not check, or a kind with a namespace, whose
    /// manifest it does not read.
    Unchecked,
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
/// carries no such kind: one with no namespace that is not of its own, at version `1`.
pub(crate) fn carried(name: &str, version: &str) -> Option<Carried> {
    let core = match name {
        "on_start" => Some(Core::OnStart),
        "transform" => Some(Core::Transform),
        "switch" => Some(Core::Switch),
        "wait" => Some(Core::Wait),
        _ => None,
    };
    if name.contains('.') {
        return Some(Carried::Unchecked);
    }
    if version != "1" {
        return None;
    }
    match core {
        Some(core) => Some(Carried::Core(core)),
        None => UNCHECKED.contains(&name).then_some(Carried::Unchecked),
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

    /// Returns how a node of the kind does its work.
    pub(crate) fn shape(self) -> Shape {
        match self {
            Self::OnStart => Shape::Trigger,
            Self::Transform => Shape::Transform,
            Self::Switch => Shape::Choice,
            Self::Wait => Shape::Wait,
        }
    }

    /// Judges `with`, a node's configuration at `at`, as far as the node's ports, and returns
    /// them, each once, with where a finding of it points: of a switch, at the first case or
    /// the default that names it, in the order written; of the others, `main`, at the node. None
    /// where a port's name is refused, or the configuration is no object, so that no edge is
    /// judged by ports half read. `with` is an empty object where the node writes none, at the
    /// node.
    pub(crate) fn configuration(
        self,
        findings: &mut Findings,
        at: &Pointer,
        with: &Value,
    ) -> Option<Ports> {
        let what = Object::Configuration(self.name());
        let main = Some(vec![(Name("main".to_owned()), at.clone())]);
        let object = findings.object(at, with, what)?;
        match self {
            Self::OnStart | Self::Transform | Self::Wait => main,
            Self::Switch => switch(findings, at, object),
        }
    }
}

/// Judges a switch's configuration, and returns its ports: each case's, then the default where
/// no case names it; none where `cases` is left out, empty or no list, or a case or a port is
/// refused, whatever the default names.
fn switch(findings: &mut Findings, at: &Pointer, object: &Map<String, Value>) -> Option<Ports> {
    let what = Object::Configuration("switch");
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
                    let Some(case) = findings.object(&at, case, Object::Case) else {
                        whole = false;
                        continue;
                    };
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

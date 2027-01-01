// SPDX-License-Identifier: Apache-2.0
//! The machine's core against `docs/spec/foundations.md` §2.2 and §2.3: what a join comes to over every combination of the states of its in-edges, the state that an edge reads from a firing, the phase of a firing, which moves only forward; against `docs/spec/machine.md` §4 the keys that the machine makes; and against machine §1, §5.1 to §5.5 and §5.8 to §5.10 a step: a run's start, what it fires, a switch, an effect and its attempts, a mounted process and how it closes, a message and what fires under its tag, a wait and its timer, the values that a run reads and its output, how it ends, what a start refuses, and the laws L1 to L5 and L9 to L12 over generated documents; and against bounds §1 a value's bound, at each point of entry that this build carries out.

#[cfg(test)]
mod edges;
#[cfg(test)]
mod effects;
#[cfg(test)]
mod joins;
#[cfg(test)]
mod judgments;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod laws;
#[cfg(test)]
mod messages;
#[cfg(test)]
mod mounted;
#[cfg(test)]
mod phases;
#[cfg(test)]
mod record;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod settlements;
#[cfg(test)]
mod starts;
#[cfg(test)]
mod statuses;
#[cfg(test)]
mod switches;
#[cfg(test)]
mod values;
#[cfg(test)]
mod waits;

/// Returns every list of `length` items drawn from `items`, with each item in each place.
#[cfg(test)]
fn every<T: Copy>(items: &[T], length: usize) -> Vec<Vec<T>> {
    (0..length).fold(vec![vec![]], |lists, _| {
        (lists.iter())
            .flat_map(|list| {
                items
                    .iter()
                    .map(|&item| [list.as_slice(), &[item]].concat())
            })
            .collect()
    })
}

/// Returns the graph that the check makes of `document`.
#[cfg(test)]
fn graph(document: &serde_json::Value) -> check::Graph {
    check::check(
        &check::parse(&document.to_string(), None).unwrap(),
        &check::LockFile::empty(),
    )
    .unwrap()
}

/// Returns a document named `graph` of `nodes` and `edges`, with `output` where it is given.
#[cfg(test)]
fn document(
    nodes: &serde_json::Value,
    edges: &serde_json::Value,
    output: Option<serde_json::Value>,
) -> serde_json::Value {
    let mut document =
        serde_json::json!({"kinegraph": 1, "name": "graph", "nodes": nodes, "edges": edges});
    if let Some(output) = output {
        document["output"] = output;
    }
    document
}

/// Returns the lock file that the check makes of one that holds `manifests`.
#[cfg(test)]
fn lock_file(manifests: &[serde_json::Value]) -> check::LockFile {
    let lock = serde_json::json!({"lock": 1, "kinds": manifests}).to_string();
    check::check_lock_file(&check::parse(&lock, None).unwrap()).unwrap()
}

/// Returns the graph that the check makes of `document`, beside a lock file that holds `manifests`.
#[cfg(test)]
fn graph_beside(document: &serde_json::Value, manifests: &[serde_json::Value]) -> check::Graph {
    check::check(
        &check::parse(&document.to_string(), None).unwrap(),
        &lock_file(manifests),
    )
    .unwrap()
}

/// Returns the digest of the revision that the tests' runs start from.
#[cfg(test)]
fn digest() -> graphs::Digest {
    format!("sha256:{}", "a".repeat(64)).parse().unwrap()
}

/// Returns the instant at which the tests' occurrences are recorded.
#[cfg(test)]
fn now() -> runs::Instant {
    "2026-12-21T09:30:00Z".parse().unwrap()
}

/// Returns the start of the run `r1` in the space `shop` from `trigger`, with `event` as its event and its input.
#[cfg(test)]
fn begun(trigger: &str, event: serde_json::Value) -> runs::Started {
    runs::Started {
        run: runs::RunId("r1".to_owned()),
        trigger: graphs::Name(trigger.to_owned()),
        event: event.clone(),
        input: event,
        space: "shop".parse().unwrap(),
    }
}

/// Returns the `started` of the run `r1` in the space `shop` from `trigger`, with `event` as its event and its input.
#[cfg(test)]
fn started(trigger: &str, event: serde_json::Value) -> runs::Occurrence {
    runs::Occurrence::Started(begun(trigger, event))
}

/// Returns the step that `occurrence` makes of the run of `graph` whose state is `state`, recorded at [`now`].
#[cfg(test)]
fn step(
    graph: &check::Graph,
    state: Option<&runs::State>,
    occurrence: &runs::Occurrence,
) -> Result<kinegraph_machine::Step, kinegraph_machine::NotApplied> {
    step_at(graph, state, occurrence, now())
}

/// Returns the step that `occurrence`, recorded at `now`, makes of the run of `graph` whose state is `state`.
#[cfg(test)]
fn step_at(
    graph: &check::Graph,
    state: Option<&runs::State>,
    occurrence: &runs::Occurrence,
    now: runs::Instant,
) -> Result<kinegraph_machine::Step, kinegraph_machine::NotApplied> {
    let digest = digest();
    kinegraph_machine::apply(graph, &digest, state, occurrence, now)
}

/// Returns the firing of `node` under the root tag.
#[cfg(test)]
fn firing(node: &str) -> runs::Firing {
    runs::Firing {
        node: graphs::Name(node.to_owned()),
        tag: kinegraph_machine::root_tag(),
    }
}

/// Returns the phase, with what it holds, that the firing of `node` under the root tag has reached in the run of `state`.
#[cfg(test)]
fn reached<'s>(state: &'s runs::State, node: &str) -> &'s runs::Reached {
    &state.firings[&firing(node)]
}

/// Returns the end of a firing that succeeded with `ports` active.
#[cfg(test)]
fn succeeded(ports: &[&str]) -> runs::Reached {
    runs::Reached::Succeeded {
        ports: (ports.iter())
            .map(|port| graphs::Name((*port).to_owned()))
            .collect(),
    }
}

/// Returns how `step` ended its run, where it asked `finish`.
#[cfg(test)]
fn ended(step: &kinegraph_machine::Step) -> Option<&runs::Ended> {
    step.commands.iter().find_map(|command| match command {
        runs::Command::Finish { key: _, ended } => Some(ended),
        runs::Command::Run(_)
        | runs::Command::Cancel { key: _ }
        | runs::Command::SetTimer { key: _, at: _ } => None,
    })
}

/// Returns the key of the first timer of the wait `node` under the root tag in the run `r1`.
#[cfg(test)]
fn wait_timer(node: &str) -> runs::TimerKey {
    wait_timer_under(node, &kinegraph_machine::root_tag())
}

/// Returns the key of the first timer of the wait `node` under `tag` in the run `r1`.
#[cfg(test)]
fn wait_timer_under(node: &str, tag: &runs::Tag) -> runs::TimerKey {
    kinegraph_machine::timer_key(
        &runs::RunId("r1".to_owned()),
        &graphs::Name(node.to_owned()),
        tag,
        runs::TimerName::Wait,
        std::num::NonZeroU32::MIN,
    )
}

/// Returns the `emitted` of the firing of `node` under the root tag, with the id `id`, on `port` with `payload`.
#[cfg(test)]
fn emitted(node: &str, id: &str, port: &str, payload: serde_json::Value) -> runs::Occurrence {
    emitted_under(node, &kinegraph_machine::root_tag(), id, port, payload)
}

/// Returns the `emitted` of the firing of `node` under `tag`, with the id `id`, on `port` with `payload`.
#[cfg(test)]
fn emitted_under(
    node: &str,
    tag: &runs::Tag,
    id: &str,
    port: &str,
    payload: serde_json::Value,
) -> runs::Occurrence {
    runs::Occurrence::Emitted(runs::Emitted {
        id: runs::ArrivalId(id.to_owned()),
        firing: runs::Firing {
            node: graphs::Name(node.to_owned()),
            tag: tag.clone(),
        },
        port: graphs::Name(port.to_owned()),
        payload,
    })
}

/// Returns the `attempt_settled` of the attempt numbered `number`, from 1, at the job of the effect `node` under the root tag in the run `r1`, with `settlement`, as a worker gave it.
#[cfg(test)]
fn attempt_settled(node: &str, number: u32, settlement: runs::Settlement) -> runs::Occurrence {
    attempt_settled_as(node, number, runs::Settled::Given(settlement))
}

/// Returns the `attempt_settled` of the attempt numbered `number`, from 1, at the job of the effect or the mounted process `node` under the root tag in the run `r1`, with `settled`.
#[cfg(test)]
fn attempt_settled_as(node: &str, number: u32, settled: runs::Settled) -> runs::Occurrence {
    attempt_settled_under(node, &kinegraph_machine::root_tag(), number, settled)
}

/// Returns the `attempt_settled` of the attempt numbered `number`, from 1, at the job of the effect or the mounted process `node` under `tag` in the run `r1`, with `settled`.
#[cfg(test)]
fn attempt_settled_under(
    node: &str,
    tag: &runs::Tag,
    number: u32,
    settled: runs::Settled,
) -> runs::Occurrence {
    let run = runs::RunId("r1".to_owned());
    let job = kinegraph_machine::job_key(&run, &graphs::Name(node.to_owned()), tag);
    runs::Occurrence::AttemptSettled {
        key: kinegraph_machine::attempt_key(&job, std::num::NonZeroU32::new(number).unwrap()),
        settlement: settled,
    }
}

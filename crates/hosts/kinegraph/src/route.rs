// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET` alone: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, `HEAD` among them, which names no call: it is judged over the table of the calls that the program serves, and refused with a problem (API §4) where it fails a step. A call in a space that it admits is answered by its route, as `space` says.
//!
//! `/readyz` fails while the server drains, and where it does not reach its store (API §2): it asks releases' tables for the spaces in which something was deployed, and the store is reached where it answers, with what it holds or with what it cannot read back, and not where it did not serve the read. Only an adapter can make its store stop, so each adapter holds its own `Unavailable` in its own tests; the route's part is what it does with the port's answer. Held by `readyz_is_answered_by_the_phase_and_then_by_one_read_of_the_spaces`, over a stand-in of the port for each of its three answers, and, over HTTP, by `readyz_is_unavailable_from_the_signal_to_stop_until_the_server_ends`, which holds the phase.

use std::net::SocketAddr;

use deployed_spaces::{DeployedSpaces, NotRead};
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use listen::{Answers, Cut, Phase, Phases, read_off};
use output::{Reason, ReasonItem, Reasons, Refusal};
use principals::{Gate, Mode, OwnAddresses};
use release_calls::DEPLOY;
use requests::{Admitted, Calls, Judge, Judged, WHOAMI, answer_whoami, json, problem};
use run_calls::{READ, START};
use runs::ServerRunner;
use serde_json::Map;
use settings::Settings;
use ui_files::File;
use worker_calls::{BEAT, SETTLE, TAKE};

use crate::serve::BOUNDS;
use crate::space::{AnsweredInSpace, Served};

/// What a request of `GET` names among the routes that ask no credential.
#[derive(Clone, Copy)]
enum Open {
    /// Whether the server lives.
    Live,
    /// Whether the server is ready.
    Ready,
    /// What the program says of itself.
    Describe,
    /// Every reason.
    Reasons,
    /// One reason.
    Reason(Reason),
    /// A file of the web page.
    File(&'static File),
}

impl Open {
    /// Returns the open route that a request of `method` on `path` names, or none where it names none and is the judge's.
    fn of(method: &Method, path: &str) -> Option<Self> {
        if method != Method::GET {
            return None;
        }
        match path {
            "/livez" => Some(Self::Live),
            "/readyz" => Some(Self::Ready),
            "/v1/describe" => Some(Self::Describe),
            "/v1/reasons" => Some(Self::Reasons),
            "/" => ui_files::file("index.html").map(Self::File),
            _ => match path.strip_prefix(Reason::ADDRESS) {
                Some(name) => Reason::named(name).map(Self::Reason),
                None => ui_files::file(path.strip_prefix('/')?).map(Self::File),
            },
        }
    }
}

/// Returns the answer of `/readyz` in `phase`, over `deployed`, what says in which spaces something was deployed: `unavailable` while the server drains, and otherwise as the one read of the spaces goes. The store is reached where it answers, with what it holds or with what it cannot read back, and not where it did not serve the read.
async fn ready(phase: Phase, deployed: &impl DeployedSpaces) -> Response<Full<Bytes>> {
    match phase {
        Phase::Draining => problem(Refusal::Unavailable),
        Phase::Serving => match deployed.spaces().await {
            Ok(_) | Err(NotRead::Unreadable) => json(&Map::new()),
            Err(NotRead::Unavailable) => problem(Refusal::Unavailable),
        },
    }
}

/// A call outside every space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnsweredOutside {
    /// access's `whoami`.
    Whoami,
}

/// Returns the calls that a server of `runner` serves: under the local runner, each call of the program; under the Temporal runner, each but the worker's three, which no worker makes there, so that a request for one names no route (API §7.1).
fn calls(runner: ServerRunner) -> Calls<AnsweredInSpace, AnsweredOutside> {
    let mut in_space = vec![
        (START, AnsweredInSpace::Start),
        (READ, AnsweredInSpace::Read),
    ];
    match runner {
        ServerRunner::Local => in_space.extend([
            (TAKE, AnsweredInSpace::Take),
            (BEAT, AnsweredInSpace::Beat),
            (SETTLE, AnsweredInSpace::Settle),
        ]),
        ServerRunner::Temporal => {}
    }
    in_space.push((DEPLOY, AnsweredInSpace::Deploy));
    Calls::new(in_space, [(WHOAMI, AnsweredOutside::Whoami)])
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
    /// What judges every request but those of the open routes.
    judge: Judge<AnsweredInSpace, AnsweredOutside>,
    /// What the calls in a space are answered over.
    served: Served,
}

impl Routes {
    /// Returns the routes of a server in `phases` whose gate is `gate`, which answers `described` where it is asked what the program says of itself, and the calls in a space over `served`.
    pub(crate) fn new(described: String, phases: Phases, gate: Gate, served: Served) -> Self {
        Self {
            described: described.into(),
            phases,
            judge: Judge::new(calls(served.runner.word()), gate, BOUNDS),
            served,
        }
    }

    /// Returns the answer of the open route `open`.
    async fn open(&self, open: Open) -> Response<Full<Bytes>> {
        match open {
            Open::Live => json(&Map::new()),
            Open::Ready => ready(self.phases.now(), &*self.served.releases).await,
            Open::Describe => {
                let answer = Response::new(Full::new(self.described.clone()));
                with(answer, CONTENT_TYPE, "application/json")
            }
            Open::Reasons => json(&Reasons::all()),
            Open::Reason(reason) => json(&ReasonItem::from(reason)),
            Open::File(file) => {
                let answer = Response::new(Full::new(Bytes::from_static(file.bytes)));
                with(answer, CONTENT_TYPE, file.media_type)
            }
        }
    }
}

impl Answers for Routes {
    type Body = Full<Bytes>;

    async fn answer(&self, request: Request<Incoming>) -> Result<Response<Full<Bytes>>, Cut> {
        let (head, body) = request.into_parts();
        if let Some(open) = Open::of(&head.method, head.uri.path()) {
            read_off(&head, body, &BOUNDS).await?;
            return Ok(self.open(open).await);
        }
        Ok(match self.judge.judge(&head, body).await? {
            Judged::Refused(refusal) => problem(refusal),
            Judged::Admitted(Admitted::Outside {
                answered: AnsweredOutside::Whoami,
                principal,
                body,
            }) => answer_whoami(&principal, &body, &*self.served.releases).await,
            Judged::Admitted(Admitted::InSpace {
                answered,
                principal,
                space,
                body,
            }) => {
                (self.served)
                    .answer(answered, &principal, &space, &body)
                    .await
            }
        })
    }
}

/// Returns the gate of a server whose settings are `settings`, and that listens on `address`.
///
/// In development, a request with no credential is the development identity where it comes from no page or from the server's own address: the settings' `address`, or else `http://localhost` and the address at which it listens, with its port where that is not the scheme's own. The settings refuse development on an address that another machine reaches. In production, the listed credentials alone are believed.
pub(crate) fn gate(settings: &Settings, address: SocketAddr) -> Gate {
    let mode = match settings.mode() {
        settings::Mode::Development => Mode::Development(settings.address().map_or_else(
            || OwnAddresses::local(address),
            |address| OwnAddresses::new(vec![address.as_str().to_owned()]),
        )),
        settings::Mode::Production => Mode::Production,
    };
    Gate {
        listed: settings.credentials().clone(),
        mode,
    }
}

/// Returns `answer` with the header `name`, as `value`.
fn with(
    mut answer: Response<Full<Bytes>>,
    name: HeaderName,
    value: &'static str,
) -> Response<Full<Bytes>> {
    answer
        .headers_mut()
        .insert(name, HeaderValue::from_static(value));
    answer
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsString;
    use std::net::SocketAddr;
    use std::sync::atomic::Ordering;

    use access::{Permission, Space};
    use deployed_spaces::NotRead;
    use http_body_util::BodyExt as _;
    use listen::Phase;
    use output::{Context, Problem, Refusal};
    use principals::{Authorization, NoPrincipal, Principal};
    use requests::{InSpace, Method, Outside};
    use runs::ServerRunner;
    use serde_json::{Value, json};
    use settings::{Given, Settings, read};

    use super::{calls, gate, ready};
    use crate::answering::Answering;
    use crate::names::PAGES;
    use crate::serve::BOUNDS;
    use crate::tables::{quoted, table};
    use crate::walked::IN_SPACE;

    /// Returns the status and the body, read as JSON, of `/readyz` answered in `phase` over `deployed`, and how often `deployed` was asked.
    fn readied(phase: Phase, deployed: &Answering) -> (u16, Value, usize) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let answer = ready(phase, deployed).await;
            let status = answer.status().as_u16();
            let bytes = answer.into_body().collect().await.unwrap().to_bytes();
            let body = serde_json::from_slice(&bytes).unwrap();
            (status, body, deployed.asked.load(Ordering::Relaxed))
        })
    }

    /// `/readyz` is answered by the phase first, and then by one read of the spaces in which something was deployed: while the server drains it is `unavailable` and nothing is read; while it serves, the store is reached where the one read is answered, with the spaces or with what cannot be read back, and not where it was not served (API §2).
    ///
    /// Scenario: `/readyz` is answered in the phase `Serving` over the port's own stand-in, `Answering`, given the spaces, then `Unreadable`, then `Unavailable`; and in the phase `Draining` over one given the spaces.
    ///
    /// Expected behavior:
    /// - in `Serving`, the first two are 200 with an empty object, and the third is 503, the problem `unavailable` whole, as the reasons give it; each asked the port once;
    /// - in `Draining`, it is 503 `unavailable`, and the port was asked no time.
    #[test]
    fn readyz_is_answered_by_the_phase_and_then_by_one_read_of_the_spaces() {
        let shop: Space = "shop".parse().unwrap();
        let unavailable = serde_json::to_value(Problem::from(Refusal::Unavailable)).unwrap();
        let rows = [
            (
                Phase::Serving,
                Ok(BTreeSet::from([shop.clone()])),
                (200, json!({}), 1),
            ),
            (
                Phase::Serving,
                Err(NotRead::Unreadable),
                (200, json!({}), 1),
            ),
            (
                Phase::Serving,
                Err(NotRead::Unavailable),
                (503, unavailable.clone(), 1),
            ),
            (
                Phase::Draining,
                Ok(BTreeSet::from([shop])),
                (503, unavailable, 0),
            ),
        ];
        for (phase, read, expected) in rows {
            let answered = readied(phase, &Answering::new(read.clone()));

            assert_eq!(answered, expected, "{phase:?} {read:?}");
        }
    }

    /// Every call that the program serves takes no more than the listener reads off a refused request, so that a refused call of any route is read whole and answered, not reset (API §1, §3).
    ///
    /// Scenario: the bound of each call of the table of a server of each runner, in a space and outside every space, is compared with the listener's bound of a body.
    ///
    /// Expected behavior:
    /// - no call's bound is past `BOUNDS.body`, under either runner.
    #[test]
    fn no_call_takes_more_than_is_read_off_a_refused_request() {
        for runner in ServerRunner::ALL {
            let calls = calls(runner);
            let bounds = (calls.in_space().map(|call| (call.route.call, call.body)))
                .chain(calls.outside().map(|call| (call.route.path, call.body)));

            let past: Vec<_> = bounds.filter(|(_, body)| *body > BOUNDS.body).collect();

            assert_eq!(past, Vec::new(), "{runner:?}");
        }
    }

    /// Returns the routes of the calls in a space that a server of `runner` serves, each as its context and its call.
    fn in_space_of(runner: ServerRunner) -> Vec<String> {
        (calls(runner).in_space())
            .map(|call| format!("{}/{}", call.route.context.name(), call.route.call))
            .collect()
    }

    /// The calls in a space that the program's tests walk are exactly those of the program's table, so that a call added to the table is walked by every test that says "each call".
    ///
    /// Scenario: the routes of the calls in a space of a server of the local runner, which serves each call of the program, each as its context and its call, are compared with the tests' list, `walked::IN_SPACE`.
    ///
    /// Expected behavior:
    /// - the two are the same routes, in the same order.
    #[test]
    fn the_tests_walk_each_call_in_a_space_of_the_program() {
        let routes = in_space_of(ServerRunner::Local);

        assert_eq!(
            routes,
            IN_SPACE
                .iter()
                .map(|&route| route.to_owned())
                .collect::<Vec<_>>()
        );
    }

    /// A server of the Temporal runner serves each call of the program but the worker's three, which no worker makes there, so that the judge finds no route for one (API §7.1).
    ///
    /// Scenario: the calls of a server of the Temporal runner, in a space and outside every space, are compared with those of a server of the local runner.
    ///
    /// Expected behavior:
    /// - in a space, the Temporal runner's are runs' `start` and `read` and releases' `deploy`: the local runner's, in their order, without `take`, `beat` and `settle`;
    /// - outside every space, the two serve the same calls.
    #[test]
    fn a_server_of_the_temporal_runner_serves_each_call_but_the_worker_s_three() {
        let worker = ["runs/take", "runs/beat", "runs/settle"];
        let outside = |runner| {
            let calls = calls(runner);
            let paths: Vec<&str> = calls.outside().map(|call| call.route.path).collect();
            paths
        };

        let temporal = in_space_of(ServerRunner::Temporal);

        let local = in_space_of(ServerRunner::Local);
        let unworked: Vec<String> = (local.into_iter())
            .filter(|route| !worker.contains(&route.as_str()))
            .collect();
        assert_eq!(temporal, ["runs/start", "runs/read", "releases/deploy"]);
        assert_eq!(temporal, unworked);
        assert_eq!(
            outside(ServerRunner::Temporal),
            outside(ServerRunner::Local)
        );
    }

    /// Returns the page that states the calls, as the program holds it among the pages.
    fn api() -> &'static str {
        let page = PAGES.iter().find(|(file, _)| *file == "api.md");
        page.map_or("", |(_, text)| *text)
    }

    /// Returns the rows of the table of calls of `context`'s section of API §7, each as its first cell's quoted text and its permission, `none` where it needs none; none where it has no such section.
    fn calls_of(context: Context) -> Vec<(String, String)> {
        let heading = format!(" {}", context.name());
        let Some((_, from)) = api().split_once("\n## 7. The calls") else {
            return Vec::new();
        };
        let Some(section) = from.split("\n### ").find(|section| {
            let line = section.lines().next().unwrap_or_default();
            line.starts_with("7.") && line.ends_with(&heading)
        }) else {
            return Vec::new();
        };
        let rows = table(section, "| Call | Permission |")
            .or_else(|| table(section, "| Route | Permission |"))
            .unwrap_or_default();
        rows.iter()
            .skip(1)
            .map(|cells| {
                let permission = quoted(&cells[2]).first().cloned();
                (
                    quoted(&cells[1]).first().cloned().unwrap_or_default(),
                    permission.unwrap_or_else(|| cells[2].clone()),
                )
            })
            .collect()
    }

    /// Returns whether a call in a space is a row of its context's table, by its name or its route, with its permission.
    fn in_space_on_page(route: &InSpace) -> bool {
        let context = route.context.name();
        let written = format!("POST /v1/spaces/{{space}}/{context}/{}", route.call);
        calls_of(route.context).iter().any(|(call, permission)| {
            (*call == route.call || *call == written) && *permission == route.permission.name()
        })
    }

    /// Returns whether a call outside every space is a row of a context's table, by its route, with its permission.
    fn outside_on_page(route: &Outside) -> bool {
        let method = match route.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        let written = format!("{method} {}", route.path);
        let needs = route.permission.map_or("none", Permission::name);
        Context::ALL.iter().any(|&context| {
            calls_of(context)
                .iter()
                .any(|(call, permission)| *call == written && *permission == needs)
        })
    }

    /// Each call that the program serves is a row of the API page's tables of calls, with the page's permission.
    ///
    /// Scenario: each call that the program serves, as a server of the local runner serves every one, is looked for in the tables of API §7: a call in a space in its context's section, by its name or its route, and one outside every space by its route; then calls planted beside them are: `whoami` by `GET`, `whoami` needing `read`, runs' `start` needing `read` and the worker's `take` needing `read`, none of which the page states, and runs' `start` needing `start` and `take` needing `work`, which it does.
    ///
    /// Expected behavior:
    /// - each of the program's calls is found, with the page's permission;
    /// - the four planted calls that the page does not state are not found, and runs' `start` needing `start` and `take` needing `work` are.
    #[test]
    fn each_call_of_the_program_is_a_row_of_the_page() {
        let calls = calls(ServerRunner::Local);
        for call in calls.in_space() {
            assert!(in_space_on_page(&call.route), "{call:?}");
        }
        for call in calls.outside() {
            assert!(outside_on_page(&call.route), "{call:?}");
        }
        assert!(calls.in_space().count() > 0);
        assert!(calls.outside().count() > 0);

        let whoami = Outside {
            method: Method::Post,
            path: "/v1/access/whoami",
            permission: None,
        };
        let start = InSpace {
            context: Context::Runs,
            call: "start",
            permission: Permission::Start,
        };
        assert!(outside_on_page(&whoami));
        assert!(in_space_on_page(&start));
        for planted in [
            Outside {
                method: Method::Get,
                ..whoami
            },
            Outside {
                permission: Some(Permission::Read),
                ..whoami
            },
        ] {
            assert!(!outside_on_page(&planted), "{planted:?}");
        }
        let read = InSpace {
            permission: Permission::Read,
            ..start
        };
        assert!(!in_space_on_page(&read));
        let take = InSpace {
            call: "take",
            permission: Permission::Work,
            ..start
        };
        assert!(in_space_on_page(&take));
        let reading = InSpace {
            permission: Permission::Read,
            ..take
        };
        assert!(!in_space_on_page(&reading));
    }

    /// Returns the settings of a start that is given the variables `variables` alone, beside a store in memory, whose settings ask for no folder.
    pub(crate) fn settings(variables: &[(&str, &str)]) -> Settings {
        let memory = [("KINEGRAPH_STORE_KIND", "memory")];
        let variables = |name: &str| {
            (memory.iter().chain(variables))
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| OsString::from(value))
        };
        let given = Given {
            config: None,
            options: &[],
            variables: &variables,
            folder: &|| None,
        };
        read(&given).unwrap()
    }

    /// A server in development gives a request with no credential the development identity where it comes from no page or from the server's own address: `http://localhost` and the address at which it listens, with its port where that is not the scheme's own, where the settings give no address, and that address alone where they give one.
    ///
    /// Scenario: the gate of a server on `127.0.0.1:5463` with no address is asked for the principal of requests with no credential, from no page, from `http://localhost:5463` and from `https://kinegraph.example.com`; then that of one whose settings give `https://kinegraph.example.com` is asked the same.
    ///
    /// Expected behavior:
    /// - with no address: `dev`, `dev`, and `foreign_origin`;
    /// - with the address: `dev`, `foreign_origin`, and `dev`.
    #[test]
    fn a_server_in_development_gives_the_development_identity_from_its_own_address() {
        let origins = [
            None,
            Some("http://localhost:5463"),
            Some("https://kinegraph.example.com"),
        ];
        let addressed = settings(&[("KINEGRAPH_ADDRESS", "https://kinegraph.example.com")]);
        let dev = Ok(Principal::development());
        let foreign = Err(NoPrincipal::ForeignOrigin);

        for (settings, given) in [
            (settings(&[]), [dev.clone(), dev.clone(), foreign.clone()]),
            (addressed, [dev.clone(), foreign, dev]),
        ] {
            let gate = gate(&settings, SocketAddr::from(([127, 0, 0, 1], 5463)));
            let principals = origins
                .map(|origin| gate.principal(Authorization::Absent, origin.map(str::as_bytes)));

            assert_eq!(principals, given);
        }
    }
}

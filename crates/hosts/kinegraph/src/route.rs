// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET` alone: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, `HEAD` among them, which names no call: it is judged over the table of the calls that the program serves, and refused with a problem (API §4) where it fails a step.
//!
//! The calls in a space are runs' `start` and `read`, the worker's `take`, `beat` and `settle`, and releases' `deploy`, each answered by its route once the judge admitted it, and only there: the one arm of an admitted call in a space hands each its principal, its space and its body. Every route is handed what the server holds once: releases' tables and runs', the map of checked graphs, the waiters of a held `read`, the server's clock and the local runner, the very values that the runner's task is handed, so that a step wakes a held `read` and a start reads the graphs that a step reads; and one count of the requests held open, which `read` and `take` count against (API §6).
//!
//! `/readyz` fails while the server drains, and where it does not reach its store (API §2): it asks releases' tables for the spaces in which something was deployed, and the store is reached where it answers, with what it holds or with what it cannot read back, and not where it did not serve the read. Only an adapter can make its store stop, so each adapter holds its own `Unavailable` in its own tests; the route's part is what it does with the port's answer. Held by `readyz_is_answered_by_the_phase_and_then_by_one_read_of_the_spaces`, over a stand-in of the port for each of its three answers, and, over HTTP, by `readyz_is_unavailable_from_the_signal_to_stop_until_the_server_ends`, which holds the phase.

use std::net::SocketAddr;
use std::sync::Arc;

use access::Space;
use deployed_spaces::{DeployedSpaces, NotRead};
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use listen::{Answers, Cut, Holds, Phase, Phases, read_off};
use output::{Reason, ReasonItem, Reasons, Refusal};
use principals::{Gate, Mode, OwnAddresses, Principal};
use release_calls::{DEPLOY, answer_deploy};
use requests::{Admitted, Calls, Judge, Judged, WHOAMI, answer_whoami, json, problem};
use run_calls::{READ, START, answer_read, answer_start};
use runner_local::LocalRunner;
use runs_clock::SystemClock;
use serde_json::{Map, Value};
use settings::Settings;
use starting::{CheckedGraphs, Waiters};
use ui_files::File;
use worker_calls::{BEAT, SETTLE, TAKE, answer_beat, answer_settle, answer_take};

use crate::serve::BOUNDS;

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

/// A call in a space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InSpace {
    /// runs' `start`.
    Start,
    /// runs' `read`.
    Read,
    /// The worker's `take`.
    Take,
    /// The worker's `beat`.
    Beat,
    /// The worker's `settle`.
    Settle,
    /// releases' `deploy`.
    Deploy,
}

/// A call outside every space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outside {
    /// access's `whoami`.
    Whoami,
}

/// Returns the calls that the program serves.
fn calls() -> Calls<InSpace, Outside> {
    Calls::new(
        [
            (START, InSpace::Start),
            (READ, InSpace::Read),
            (TAKE, InSpace::Take),
            (BEAT, InSpace::Beat),
            (SETTLE, InSpace::Settle),
            (DEPLOY, InSpace::Deploy),
        ],
        [(WHOAMI, Outside::Whoami)],
    )
}

/// What the calls in a space are answered over, each held once by the server: what the runner's task is handed, the runner, and the count of the requests held open.
pub(crate) struct Served {
    /// releases' tables in the store: what keeps the deployments, and says in which spaces something was deployed.
    pub(crate) releases: Arc<releases_sqlite::Tables>,
    /// runs' tables in the store: what keeps the runs.
    pub(crate) runs: Arc<runs_sqlite::Tables>,
    /// The map of checked graphs, which a start reads and the runner's steps read.
    pub(crate) graphs: Arc<CheckedGraphs>,
    /// The waiters of a held `read`, which a step or a hand-out of their run wakes.
    pub(crate) waiters: Arc<Waiters>,
    /// The server's clock.
    pub(crate) clock: Arc<SystemClock>,
    /// The local runner, through which a start is carried out and a worker's calls are answered.
    pub(crate) runner: LocalRunner,
    /// The count of the requests held open, which `read` and `take` count against (API §6).
    pub(crate) holds: Holds,
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
    /// What judges every request but those of the open routes.
    judge: Judge<InSpace, Outside>,
    /// What the calls in a space are answered over.
    served: Served,
}

impl Routes {
    /// Returns the routes of a server in `phases` whose gate is `gate`, which answers `described` where it is asked what the program says of itself, and the calls in a space over `served`.
    pub(crate) fn new(described: String, phases: Phases, gate: Gate, served: Served) -> Self {
        Self {
            described: described.into(),
            phases,
            judge: Judge::new(calls(), gate, BOUNDS),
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
                answered: Outside::Whoami,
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

impl Served {
    /// Returns the answer of `call`, a call in `space` that the judge admitted, of `principal` with `body`, by its route.
    async fn answer(
        &self,
        call: InSpace,
        principal: &Principal,
        space: &Space,
        body: &Map<String, Value>,
    ) -> Response<Full<Bytes>> {
        let served = self;
        match call {
            InSpace::Start => {
                answer_start(
                    principal,
                    space,
                    body,
                    &*served.runs,
                    &*served.releases,
                    &served.graphs,
                    &served.runner,
                    &*served.clock,
                )
                .await
            }
            InSpace::Read => {
                let (runs, clock) = (&*served.runs, &*served.clock);
                answer_read(space, body, runs, &served.waiters, clock, &served.holds).await
            }
            InSpace::Take => answer_take(space, body, &served.runner, &served.holds).await,
            InSpace::Beat => answer_beat(space, body, &served.runner).await,
            InSpace::Settle => answer_settle(space, body, &served.runner).await,
            InSpace::Deploy => answer_deploy(space, body, &*served.releases).await,
        }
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
mod tests {
    use std::ffi::OsString;
    use std::future::Future;
    use std::net::SocketAddr;
    use std::pin::{Pin, pin};
    use std::task::{Context as Polled, Poll, Waker};

    use access::{Permission, Space};
    use http_body_util::{BodyExt as _, Full};
    use hyper::Response;
    use hyper::body::Bytes;
    use output::{Context, Problem, Refusal};
    use principals::{Authorization, NoPrincipal, Principal};
    use requests::{InSpace, Method, Outside};
    use runner::cases;
    use serde_json::{Value, json};
    use settings::{Given, Mode, Settings, Store, read};

    use std::collections::BTreeSet;

    use deployed_spaces::{DeployedSpaces, NotRead};
    use listen::Phase;

    use super::{InSpace as Answered, Served, calls, gate, ready};
    use crate::migrate::MOVES;
    use crate::names::PAGES;
    use crate::serve::{Kept, served};
    use crate::tables::{quoted, table};

    /// Returns what the calls in a space are answered over a store in memory, made and moved by the program's moves, which holds `held` requests open at once, with the runner's task spawned on the runtime that the caller runs on.
    fn in_memory(held: usize) -> Served {
        let opened = store::served(&Store::Memory, MOVES, Mode::Development, store::BUSY).unwrap();
        let kept = Kept {
            runs: runs_sqlite::Tables::new(opened.further().unwrap()),
            releases: releases_sqlite::Tables::new(opened.connection),
        };
        let (served, task) = served(kept, held);
        drop(tokio::spawn(task.go_on()));
        served
    }

    /// Returns the status, the body read as JSON and the `Retry-After` of `answer`, the last empty where it has none.
    async fn read_back(answer: Response<Full<Bytes>>) -> (u16, Value, String) {
        let status = answer.status().as_u16();
        let after = answer.headers().get("retry-after");
        let after = after.map_or("", |value| value.to_str().unwrap()).to_owned();
        let bytes = answer.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap(), after)
    }

    /// Returns what the call `call` in `shop`, of the development identity with `body`, is answered by `served`.
    async fn asked(served: &Served, call: Answered, body: &Value) -> (u16, Value, String) {
        let shop: Space = "shop".parse().unwrap();
        let body = body.as_object().unwrap();
        read_back(
            served
                .answer(call, &Principal::development(), &shop, body)
                .await,
        )
        .await
    }

    /// Polls `asked` once, with a waker that wakes nothing.
    fn polled<F: Future>(asked: Pin<&mut F>) -> Poll<F::Output> {
        asked.poll(&mut Polled::from_waker(Waker::noop()))
    }

    /// A `read` and a `take` that wait are counted against one number of requests held open (API §6): where a `take` holds the one request that there may be, a `read` that waits is refused for their number, and once the `take` is dropped, it is held.
    ///
    /// Scenario: what the calls are answered over is made over a store in memory that holds one request open at once, its runner's task spawned; as the development identity, the thin workflow of the runner port's cases is deployed in `shop` by `deploy`, a run of it is started by `start` with an order of 500 cents, and read once the runner is idle; a `take` of a kind that no run asks for, which waits a minute, is polled once; a `read` of the run past its record's number, which waits a minute, is asked; then the `take` is dropped, and the `read` is polled once again.
    ///
    /// Expected behavior:
    /// - the deployment is numbered 1, and the run is `started`;
    /// - the `take` is held, with no answer;
    /// - the `read` is answered at its first poll: 503 `unavailable`, with `Retry-After: 15`;
    /// - once the `take` is dropped, the `read` is held, with no answer.
    #[test]
    fn read_and_take_are_counted_against_one_number() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let served = in_memory(1);
            let thin = cases().into_iter().find(|case| case.name == "thin_big");
            let thin = thin.unwrap();
            let manifests: Vec<Value> = (thin.manifests.iter())
                .map(|text| serde_json::from_str(text).unwrap())
                .collect();
            let document: Value = serde_json::from_str(thin.document).unwrap();
            let deploy = json!({"workflows": [{"document": document}], "manifests": manifests});
            let start = json!({"workflow": "thin", "event": thin.event});

            let (deployed, deployment, _) = asked(&served, Answered::Deploy, &deploy).await;
            let (_, started, _) = asked(&served, Answered::Start, &start).await;
            let _idle = served.runner.idle().await.unwrap();
            let run = &started["run"];
            let (_, record, _) = asked(&served, Answered::Read, &json!({"run": run})).await;
            let take = json!({
                "protocol": 1,
                "name": "refunds-1",
                "build": "4fc4313",
                "kinds": ["shop.other@1"],
                "max_jobs": 1,
                "wait_seconds": 60,
            });
            let shop: Space = "shop".parse().unwrap();
            let dev = Principal::development();
            let mut taking =
                Box::pin(served.answer(Answered::Take, &dev, &shop, take.as_object().unwrap()));
            let held = polled(taking.as_mut()).is_pending();
            let waits = json!({"run": run, "after": record["number"], "wait_seconds": 60});
            let mut reading =
                pin!(served.answer(Answered::Read, &dev, &shop, waits.as_object().unwrap(),));
            let Poll::Ready(refused) = polled(reading.as_mut()) else {
                panic!("a read that waits past the requests held open is answered at once");
            };
            let refused = read_back(refused).await;
            drop(taking);
            let mut again =
                pin!(served.answer(Answered::Read, &dev, &shop, waits.as_object().unwrap(),));

            assert_eq!((deployed, &deployment["number"]), (200, &json!(1)));
            assert_eq!(started["verdict"], "started");
            assert!(held);
            assert_eq!(
                (refused.0, &refused.1["reason"], refused.2.as_str()),
                (503, &json!("unavailable"), "15")
            );
            assert!(polled(again.as_mut()).is_pending());
        });
    }

    /// What says in which spaces something was deployed, standing in for a store: it gives the one answer that it holds, and keeps nothing.
    struct Answering(Result<BTreeSet<Space>, NotRead>);

    impl DeployedSpaces for Answering {
        fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, NotRead>> + Send {
            std::future::ready(self.0.clone())
        }
    }

    /// `/readyz` of a server that serves is answered by one read of the spaces in which something was deployed: the store is reached where the read is answered, with the spaces or with what cannot be read back, and not where it was not served (API §2).
    ///
    /// Scenario: `/readyz` is answered in the phase `Serving` over a stand-in of the port that gives the spaces, one that gives `Unreadable`, and one that gives `Unavailable`.
    ///
    /// Expected behavior:
    /// - the first two are 200 with an empty object;
    /// - the third is 503, the problem `unavailable` whole, as the reasons give it.
    #[test]
    fn readyz_is_answered_by_the_phase_and_then_by_one_read_of_the_spaces() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let shop: Space = "shop".parse().unwrap();
        let rows = [
            (Ok(BTreeSet::from([shop])), 200, json!({})),
            (Err(NotRead::Unreadable), 200, json!({})),
            (
                Err(NotRead::Unavailable),
                503,
                serde_json::to_value(Problem::from(Refusal::Unavailable)).unwrap(),
            ),
        ];
        for (read, status, body) in rows {
            let answered = runtime.block_on(async {
                let answer = ready(Phase::Serving, &Answering(read.clone())).await;
                let (status, body, _) = read_back(answer).await;
                (status, body)
            });

            assert_eq!(answered, (status, body), "{read:?}");
        }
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
    /// Scenario: each call that the program serves is looked for in the tables of API §7: a call in a space in its context's section, by its name or its route, and one outside every space by its route; then calls planted beside them are: `whoami` by `GET`, `whoami` needing `read`, runs' `start` needing `read` and the worker's `take` needing `read`, none of which the page states, and runs' `start` needing `start` and `take` needing `work`, which it does.
    ///
    /// Expected behavior:
    /// - each of the program's calls is found, with the page's permission;
    /// - the four planted calls that the page does not state are not found, and runs' `start` needing `start` and `take` needing `work` are.
    #[test]
    fn each_call_of_the_program_is_a_row_of_the_page() {
        let calls = calls();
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
    fn settings(variables: &[(&str, &str)]) -> Settings {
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

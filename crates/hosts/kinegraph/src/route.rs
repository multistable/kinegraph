// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET` alone: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, `HEAD` among them, which names no call: it is judged over the table of the calls that the program serves, and refused with a problem (API §4) where it fails a step. A call in a space that it admits is answered by its route, as `space` says.
//!
//! `/readyz` fails while the server drains, and where it does not reach its store (API §2): it asks releases' tables for the spaces in which something was deployed, and the store is reached where it answers, with what it holds or with what it cannot read back, and not where it did not serve the read. Only an adapter can make its store stop, so each adapter holds its own `Unavailable` in its own tests; the route's part is what it does with the port's answer. Held by `readyz_is_answered_by_the_phase_and_then_by_one_read_of_the_spaces`, over a stand-in of the port for each of its three answers, and, over HTTP, by `readyz_is_unavailable_from_the_signal_to_stop_until_the_server_ends`, which holds the phase.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::SystemTime;

use deployed_spaces::{DeployedSpaces, NotRead};
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use identity_provider_keys_http::KeysOverHttp;
use listen::{Answers, Cut, Phase, Phases, read_off};
use output::{Reason, ReasonItem, Reasons, Refusal};
use principals::{Gate, Mode, OwnAddresses};
use release_calls::{DEPLOY, DEPLOYMENT, PLAN};
use requests::{Admitted, Calls, Judge, Judged, WHOAMI, answer_whoami, json, problem};
use run_calls::{MESSAGE, READ, START};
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
        (MESSAGE, AnsweredInSpace::Message),
    ];
    match runner {
        ServerRunner::Local => in_space.extend([
            (TAKE, AnsweredInSpace::Take),
            (BEAT, AnsweredInSpace::Beat),
            (SETTLE, AnsweredInSpace::Settle),
        ]),
        ServerRunner::Temporal => {}
    }
    in_space.extend([
        (DEPLOY, AnsweredInSpace::Deploy),
        (PLAN, AnsweredInSpace::Plan),
        (DEPLOYMENT, AnsweredInSpace::Deployment),
    ]);
    Calls::new(in_space, [(WHOAMI, AnsweredOutside::Whoami)])
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
    /// What judges every request but those of the open routes.
    judge: Judge<AnsweredInSpace, AnsweredOutside, KeysOverHttp>,
    /// What the calls in a space are answered over.
    served: Served,
}

impl Routes {
    /// Returns the routes of a server in `phases` whose gate is `gate` and whose identity providers' keys are `keys`, which answers `described` where it is asked what the program says of itself, and the calls in a space over `served`.
    pub(crate) fn new(
        described: String,
        phases: Phases,
        gate: Gate,
        keys: KeysOverHttp,
        served: Served,
    ) -> Self {
        Self {
            described: described.into(),
            phases,
            judge: Judge::new(calls(served.runner.word()), gate, BOUNDS).with_keys(keys),
            served,
        }
    }

    /// Returns the answer of the open route `open`.
    async fn open(&self, open: Open) -> Response<Full<Bytes>> {
        match open {
            Open::Live => json(&Map::new()),
            Open::Ready => ready(self.phases.now(), &self.served.kept).await,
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
            }) => answer_whoami(&principal, &body, &self.served.kept).await,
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
/// In development, a request with no credential is the development identity where it comes from no page or from the server's own address: the settings' `address`, or else `http://localhost` and the address at which it listens, with its port where that is not the scheme's own. The settings refuse development on an address that another machine reaches. In either mode, a credential is believed that the settings list, or that an identity provider of the settings signed; in production, no request is without one.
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
        identity_providers: settings.identity_providers().clone(),
        mode,
    }
}

/// Returns the keys of the identity providers that `settings` name, each read where the settings say once a credential needs one, over the system's clock, against which a credential's instants are judged too.
#[expect(
    clippy::disallowed_methods,
    reason = "the host hands over the clock that the keys' age and a credential's instants are judged by"
)]
pub(crate) fn keys(settings: &Settings) -> KeysOverHttp {
    let places = settings.identity_provider_keys().iter().cloned();
    KeysOverHttp::new(places, Arc::new(SystemTime::now))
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
pub(crate) mod tests;

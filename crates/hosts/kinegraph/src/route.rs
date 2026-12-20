// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET`, and `HEAD`, whose answer the listener sends without its body: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, over the table of the calls that the program serves, and is refused with a problem (API §4) where it fails a step.

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use listen::{Answers, Cut, Phase, Phases, read_off};
use output::{Reason, Reasons, Refusal};
use principals::{Gate, Listed, Mode, OwnAddresses};
use requests::{Judge, Judged, Table, WHOAMI, answer_whoami, json, problem};
use ui_files::File;

use crate::deployed::NothingDeployed;
use crate::serve::BOUNDS;

/// What a request of `GET` or `HEAD` names among the routes that ask no credential.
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
    /// One reason, where the path names one.
    Reason(Option<Reason>),
    /// A file of the web page.
    File(&'static File),
}

impl Open {
    /// Returns the open route that a request of `method` on `path` names, or none where it names none and is the judge's.
    fn of(method: &Method, path: &str) -> Option<Self> {
        if method != Method::GET && method != Method::HEAD {
            return None;
        }
        match path {
            "/livez" => Some(Self::Live),
            "/readyz" => Some(Self::Ready),
            "/v1/describe" => Some(Self::Describe),
            "/v1/reasons" => Some(Self::Reasons),
            "/" => ui_files::file("index.html").map(Self::File),
            _ => match path.strip_prefix(Reason::ADDRESS) {
                Some(name) => Some(Self::Reason(Reason::named(name))),
                None => ui_files::file(path.strip_prefix('/')?).map(Self::File),
            },
        }
    }
}

/// A call that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    /// access's `whoami`.
    Whoami,
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
    /// What judges every request but those of the open routes.
    judge: Judge<Call>,
    /// What says in which spaces something was deployed.
    deployed: NothingDeployed,
}

impl Routes {
    /// Returns the routes of a server in `phases` that listens on `port`, which answers `described` where it is asked what the program says of itself.
    ///
    /// It runs in development mode, which lists no credential: a request with none is the development identity where it comes from no page or from the server's own address, `http://127.0.0.1` or `http://localhost` with `port`.
    pub(crate) fn new(described: String, phases: Phases, port: u16) -> Self {
        let table: Table<Call> = [(WHOAMI, Call::Whoami)].into_iter().collect();
        let gate = Gate {
            listed: Listed::default(),
            mode: Mode::Development(OwnAddresses::local(port)),
        };
        Self {
            described: described.into(),
            phases,
            judge: Judge::new(table, gate, BOUNDS),
            deployed: NothingDeployed,
        }
    }

    /// Returns the answer of the open route `open`.
    fn open(&self, open: Open) -> Response<Full<Bytes>> {
        match open {
            Open::Live => json(&serde_json::Map::new()),
            Open::Ready => match self.phases.now() {
                Phase::Serving => json(&serde_json::Map::new()),
                Phase::Draining => problem(Refusal::Unavailable),
            },
            Open::Describe => {
                let answer = Response::new(Full::new(self.described.clone()));
                with(answer, CONTENT_TYPE, "application/json")
            }
            Open::Reasons => json(&Reasons::all()),
            Open::Reason(reason) => (Reasons::all().items.into_iter())
                .find(|item| Some(item.reason) == reason)
                .map_or_else(|| problem(Refusal::NotFound), |item| json(&item)),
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
            return Ok(self.open(open));
        }
        Ok(match self.judge.judge(&head, body).await? {
            Judged::Refused(refusal) => problem(refusal),
            Judged::Admitted(admitted) => match admitted.call {
                Call::Whoami => answer_whoami(&admitted, &self.deployed).await,
            },
        })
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

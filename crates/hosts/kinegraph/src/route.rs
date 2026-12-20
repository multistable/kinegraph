// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET` alone: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, `HEAD` among them, which names no call: it is judged over the table of the calls that the program serves, and refused with a problem (API §4) where it fails a step.

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use listen::{Answers, Cut, Phase, Phases, read_off};
use output::{Reason, ReasonItem, Reasons, Refusal};
use principals::{Gate, Mode, OwnAddresses};
use requests::{Judge, Judged, Table, WHOAMI, answer_whoami, json, problem};
use settings::Settings;
use ui_files::File;

use crate::deployed::NothingDeployed;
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
    /// Returns the routes of a server in `phases` whose gate is `gate`, which answers `described` where it is asked what the program says of itself.
    pub(crate) fn new(described: String, phases: Phases, gate: Gate) -> Self {
        let table: Table<Call> = [(WHOAMI, Call::Whoami)].into_iter().collect();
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

/// Returns the gate of a server whose settings are `settings`, and that listens on `port`.
///
/// In development, a request with no credential is the development identity where it comes from no page or from the server's own address: the settings' `address`, or else `http://127.0.0.1`, `http://localhost` and `http://[::1]` with `port`. The settings refuse development on an address that another machine reaches. In production, the listed credentials alone are believed.
pub(crate) fn gate(settings: &Settings, port: u16) -> Gate {
    let mode = match settings.mode() {
        settings::Mode::Development => Mode::Development(settings.address().map_or_else(
            || OwnAddresses::local(port),
            |address| OwnAddresses::new(vec![address.as_str().to_owned()]),
        )),
        settings::Mode::Production => Mode::Production,
    };
    Gate {
        listed: settings.credentials().iter().cloned().collect(),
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
    use std::path::Path;

    use principals::{Authorization, NoPrincipal, Principal};
    use settings::{Given, Settings, read};

    use super::gate;

    /// Returns the settings of a start that is given the variables `variables` alone.
    fn settings(variables: &[(&str, &str)]) -> Settings {
        let variables = |name: &str| {
            (variables.iter())
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| OsString::from(value))
        };
        let given = Given {
            config: None,
            options: &[],
            variables: &variables,
            folder: Path::new("."),
        };
        read(&given).unwrap()
    }

    /// A server in development gives a request with no credential the development identity where it comes from no page or from the server's own address: the three of this machine with its port where the settings give no address, and that address alone where they give one.
    ///
    /// Scenario: the gate of a server on port 5463 with no address is asked for the principal of requests with no credential, from no page, from `http://localhost:5463` and from `https://kinegraph.example.com`; then that of one whose settings give `https://kinegraph.example.com` is asked the same.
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
            let gate = gate(&settings, 5463);
            let principals = origins
                .map(|origin| gate.principal(Authorization::Absent, origin.map(str::as_bytes)));

            assert_eq!(principals, given);
        }
    }
}

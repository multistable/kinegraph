// SPDX-License-Identifier: Apache-2.0
//! The server's routes: those that ask no credential (API §2), which the host answers itself, and every other, which access's judge judges in API §3's order before its call answers it.
//!
//! The open routes take `GET` alone: `/livez`, whether the server lives; `/readyz`, whether to send it calls; `/v1/describe`, what the program says of itself; `/v1/reasons` and `/v1/reasons/{reason}`, why a request can be refused; and the files of the web page, its index at `/`. Every other request is the judge's, `HEAD` among them, which names no call: it is judged over the table of the calls that the program serves, and refused with a problem (API §4) where it fails a step.

use std::net::SocketAddr;

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Response};
use listen::{Answers, Cut, Phase, Phases, read_off};
use output::{Reason, ReasonItem, Reasons, Refusal};
use principals::{Gate, Mode, OwnAddresses};
use requests::{Admitted, Judge, Judged, Table, WHOAMI, answer_whoami, json, problem};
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

/// A call in a space that the program serves, by what answers it: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InSpace {}

/// A call outside every space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outside {
    /// access's `whoami`.
    Whoami,
}

/// Returns the table of the calls that the program serves.
fn table() -> Table<InSpace, Outside> {
    Table::new([], [(WHOAMI, Outside::Whoami)])
}

/// What answers each call of the server.
pub(crate) struct Routes {
    /// The program's description, as the command prints it.
    described: Bytes,
    /// Where the server is in its run, which readiness follows.
    phases: Phases,
    /// What judges every request but those of the open routes.
    judge: Judge<InSpace, Outside>,
    /// What says in which spaces something was deployed.
    deployed: NothingDeployed,
}

impl Routes {
    /// Returns the routes of a server in `phases` whose gate is `gate`, which answers `described` where it is asked what the program says of itself.
    pub(crate) fn new(described: String, phases: Phases, gate: Gate) -> Self {
        Self {
            described: described.into(),
            phases,
            judge: Judge::new(table(), gate, BOUNDS),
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
            Judged::Admitted(Admitted::Outside {
                call: Outside::Whoami,
                principal,
                body,
            }) => answer_whoami(&principal, &body, &self.deployed).await,
            Judged::Admitted(Admitted::InSpace {
                call,
                principal: _,
                space: _,
                body: _,
            }) => match call {},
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
mod tests {
    use std::ffi::OsString;
    use std::net::SocketAddr;

    use access::Permission;
    use output::Context;
    use principals::{Authorization, NoPrincipal, Principal};
    use requests::{InSpace, Method, Outside};
    use settings::{Given, Settings, read};

    use super::{gate, table};
    use crate::tables::{quoted, table as page_table};

    /// The page that states the calls, as the repository holds it.
    const API: &str = include_str!("../../../../docs/spec/api.md");

    /// Returns how the pages write a context's name.
    fn context_name(context: Context) -> String {
        serde_json::to_value(context)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Returns how the pages write a permission's name.
    fn permission_name(permission: Permission) -> String {
        serde_json::to_value(permission)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Returns the rows of the table of calls of `context`'s section of API §7, each as its first cell's quoted text and its permission, `none` where it needs none; none where it has no such section.
    fn calls_of(context: Context) -> Vec<(String, String)> {
        let heading = format!(" {}", context_name(context));
        let Some((_, from)) = API.split_once("\n## 7. The calls") else {
            return Vec::new();
        };
        let Some(section) = from.split("\n### ").find(|section| {
            let line = section.lines().next().unwrap_or_default();
            line.starts_with("7.") && line.ends_with(&heading)
        }) else {
            return Vec::new();
        };
        let rows = page_table(section, "| Call | Permission |")
            .or_else(|| page_table(section, "| Route | Permission |"))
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
    fn in_space_on_page(row: &InSpace) -> bool {
        let context = context_name(row.context);
        let route = format!("POST /v1/spaces/{{space}}/{context}/{}", row.call);
        calls_of(row.context).iter().any(|(call, permission)| {
            (*call == row.call || *call == route) && *permission == permission_name(row.permission)
        })
    }

    /// Returns whether a call outside every space is a row of a context's table, by its route, with its permission.
    fn outside_on_page(row: &Outside) -> bool {
        let method = match row.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        let route = format!("{method} {}", row.path);
        let needs = row
            .permission
            .map_or_else(|| "none".to_owned(), permission_name);
        Context::ALL.iter().any(|&context| {
            calls_of(context)
                .iter()
                .any(|(call, permission)| *call == route && *permission == needs)
        })
    }

    /// Each call that the program serves is a row of the API page's tables of calls, with the page's permission.
    ///
    /// Scenario: each call of the program's table is looked for in the tables of API §7: a call in a space in its context's section, by its name or its route, and one outside every space by its route; then calls planted beside them are: `whoami` by `GET`, `whoami` needing `read`, and runs' `start` needing `read`, none of which the page states, and runs' `start` needing `start`, which it does.
    ///
    /// Expected behavior:
    /// - each of the program's calls is found, with the page's permission;
    /// - the three planted calls that the page does not state are not found, and runs' `start` needing `start` is.
    #[test]
    fn each_call_of_the_program_is_a_row_of_the_page() {
        let table = table();
        for row in table.in_space() {
            assert!(in_space_on_page(&row.route), "{row:?}");
        }
        for row in table.outside() {
            assert!(outside_on_page(&row.route), "{row:?}");
        }
        assert!(table.outside().count() > 0);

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
    }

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

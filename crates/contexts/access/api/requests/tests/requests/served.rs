// SPDX-License-Identifier: Apache-2.0
//! What the suites serve: a table of planted calls, a listed credential of each role for one space and for every space, and a reply checked as a problem.

use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::time::Duration;

use access::{Permission, Role, Space};
use deployed_spaces::{DeployedSpaces, Unavailable};
use http_body_util::{BodyExt as _, Full};
use hyper::Request;
use hyper::body::Bytes;
use hyper::header::{CONTENT_TYPE, HeaderMap, HeaderValue, WWW_AUTHENTICATE};
use kinegraph_requests::{
    Judge, Judged, Method, Route, Row, Table, WHOAMI, answer_whoami, json, problem,
};
use listen::Bounds;
use output::{Context, Reason};
use principals::{Gate, Listed, ListedCredential, Mode, OwnAddresses, Scope};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

/// The most bytes of a planted call's body.
pub(crate) const PLANTED: usize = 1_024;

/// The listener's bounds, within which a refused request's body is read off.
pub(crate) const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(1),
    body: 4_096,
    body_time: Duration::from_secs(1),
    connections: 1,
    drain_time: Duration::from_secs(1),
};

/// The port that the suites' server listens on.
pub(crate) const PORT: u16 = 5463;

/// The space that the credentials for one space are for.
pub(crate) const OWN: &str = "north";

/// Another space.
pub(crate) const OTHER: &str = "south";

/// What the suites' program answers a call by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Planted {
    /// A call of runs in a space, which needs this permission.
    InSpace(Permission),
    /// The server's metrics, outside every space, which need `read`.
    Metrics,
    /// access's own call.
    Whoami,
}

/// Returns the name of the planted call that needs `permission`.
pub(crate) const fn call(permission: Permission) -> &'static str {
    match permission {
        Permission::Read => "read",
        Permission::Plan => "plan",
        Permission::Start => "start",
        Permission::Message => "message",
        Permission::Stop => "stop",
        Permission::Answer => "answer",
        Permission::Label => "label",
        Permission::Deploy => "deploy",
        Permission::Delete => "delete",
        Permission::Work => "work",
        Permission::HandIn => "hand_in",
    }
}

/// Returns the address of the planted call that needs `permission`, in `space`.
pub(crate) fn address(space: &str, permission: Permission) -> String {
    format!("/v1/spaces/{space}/runs/{}", call(permission))
}

/// Returns the table: a call in a space for each permission, the metrics, and `whoami`.
pub(crate) fn table() -> Table<Planted> {
    Permission::ALL
        .iter()
        .map(|&permission| {
            let route = Route::InSpace {
                context: Context::Runs,
                call: call(permission),
                permission,
            };
            (
                Row {
                    route,
                    body: PLANTED,
                },
                Planted::InSpace(permission),
            )
        })
        .chain([
            (
                Row {
                    route: Route::Outside {
                        method: Method::Get,
                        path: "/metrics",
                        permission: Some(Permission::Read),
                    },
                    body: PLANTED,
                },
                Planted::Metrics,
            ),
            (WHOAMI, Planted::Whoami),
        ])
        .collect()
}

/// Where a listed credential gives its role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    /// In [`OWN`] alone.
    Own,
    /// In every space.
    Every,
}

/// Returns the listed credential of `role` for `scope`: 43 characters of the listed form, which say whose it is.
pub(crate) fn credential(role: Role, scope: For) -> String {
    let scope = match scope {
        For::Own => OWN,
        For::Every => "every",
    };
    format!("{:_<43}", format!("{}-{scope}", role.name()))
}

/// Returns the `Authorization` header that presents the listed credential of `role` for `scope`.
pub(crate) fn bearer(role: Role, scope: For) -> String {
    format!("Bearer {}", credential(role, scope))
}

/// Returns the judge of [`table`] in `mode`, which lists a credential of each role for [`OWN`] and for every space.
pub(crate) fn judge(mode: Mode) -> Option<Judge<Planted>> {
    let own: Space = OWN.parse().ok()?;
    let listed = Role::ALL
        .iter()
        .flat_map(|&role| {
            [
                (For::Own, Scope::One(own.clone())),
                (For::Every, Scope::Every),
            ]
            .map(|(scope, given)| ListedCredential {
                name: credential(role, scope).trim_end_matches('_').to_owned(),
                role,
                scope: given,
                sha256: Sha256::digest(credential(role, scope).as_bytes()).into(),
            })
        })
        .collect::<Listed>();
    Some(Judge::new(table(), Gate { listed, mode }, BOUNDS))
}

/// Returns the judge of a server in production mode.
pub(crate) fn production() -> Option<Judge<Planted>> {
    judge(Mode::Production)
}

/// Returns the judge of a server in development mode on [`PORT`], which its settings say no address of.
pub(crate) fn development() -> Option<Judge<Planted>> {
    judge(Mode::Development(OwnAddresses::local(PORT)))
}

/// An adapter of the port that answers with what it was given.
pub(crate) struct Deployed(pub(crate) Result<BTreeSet<Space>, Unavailable>);

impl DeployedSpaces for Deployed {
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send {
        ready(self.0.clone())
    }
}

/// A request, as a suite writes it.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    /// Its method.
    method: &'static str,
    /// Its address.
    path: String,
    /// Its headers.
    headers: Vec<(&'static str, String)>,
    /// Its body.
    body: Vec<u8>,
}

impl Asked {
    /// Returns a `POST` to `path` with no header and no body.
    pub(crate) fn post(path: &str) -> Self {
        Self {
            method: "POST",
            path: path.to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Returns a `GET` to `path` with no header and no body.
    pub(crate) fn get(path: &str) -> Self {
        Self {
            method: "GET",
            ..Self::post(path)
        }
    }

    /// Returns the request with the header `name` of `value` added.
    pub(crate) fn with(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_owned()));
        self
    }

    /// Returns the request with the body `body`.
    pub(crate) fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Returns the request as hyper takes it, or none where it is not one.
    fn request(&self) -> Option<Request<Full<Bytes>>> {
        let mut request = Request::builder().method(self.method).uri(&self.path);
        for (name, value) in &self.headers {
            request = request.header(*name, value);
        }
        request.body(Full::from(self.body.clone())).ok()
    }
}

/// A reply, as a suite reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replied {
    /// Its status.
    pub(crate) status: u16,
    /// Its headers.
    pub(crate) headers: HeaderMap,
    /// Its body.
    pub(crate) body: Vec<u8>,
}

impl Replied {
    /// Returns its body, read as JSON, or none where it is not JSON.
    pub(crate) fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// Returns the reply to `asked`, judged by `judge` and answered as the suites' program answers it, with `deployed` for `whoami`; or none where the request is cut off.
pub(crate) fn served(
    judge: &Judge<Planted>,
    deployed: &Deployed,
    asked: &Asked,
) -> Option<Replied> {
    let request = asked.request()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .ok()?;
    runtime.block_on(async {
        let (head, body) = request.into_parts();
        let reply = match judge.judge(&head, body).await.ok()? {
            Judged::Refused(refusal) => problem(refusal),
            Judged::Admitted(admitted) => match admitted.call {
                Planted::Whoami => answer_whoami(&admitted, deployed).await,
                Planted::InSpace(_) | Planted::Metrics => json(&json!({
                    "principal": admitted.principal.name(),
                    "space": admitted.space.as_ref().map(Space::as_str),
                    "members": admitted.body.len(),
                })),
            },
        };
        let (parts, body) = reply.into_parts();
        let body = body.collect().await.ok()?.to_bytes().to_vec();
        Some(Replied {
            status: parts.status.as_u16(),
            headers: parts.headers,
            body,
        })
    })
}

/// Returns the reply to `asked` by the judge of a server in production mode, with no space deployed.
pub(crate) fn in_production(asked: &Asked) -> Option<Replied> {
    served(&production()?, &Deployed(Ok(BTreeSet::new())), asked)
}

/// Returns the reason of a reply that is a problem as API §4 writes one, or none where it is not: as `application/problem+json`, with the seven members and no other, its reason's address, status, class, title and fix, details under its reason's keys alone, and `WWW-Authenticate: Bearer` where its status is 401 and nowhere else (the judge gives no 401 of the door's).
pub(crate) fn problem_of(replied: &Replied) -> Option<Reason> {
    let media = replied.headers.get(CONTENT_TYPE)?.to_str().ok()?;
    let value = replied.json()?;
    let members = value.as_object()?;
    let reason = Reason::named(members.get("reason")?.as_str()?)?;
    let details = members.get("details")?.as_object()?;
    let challenge = replied
        .headers
        .get(WWW_AUTHENTICATE)
        .map(HeaderValue::as_bytes);
    let written = media == "application/problem+json"
        && members.keys().map(String::as_str).collect::<BTreeSet<_>>()
            == BTreeSet::from([
                "type", "status", "title", "code", "reason", "details", "fix",
            ])
        && members.get("type")?.as_str()? == reason.address()
        && members.get("status")?.as_u64()? == u64::from(reason.status())
        && replied.status == reason.status()
        && members.get("title")?.as_str()? == reason.title()
        && members.get("code")?.as_str()? == reason.class().name()
        && members.get("fix")?.as_str()? == reason.fix()
        && (details.keys()).all(|key| reason.details().contains(&key.as_str()))
        && (challenge == Some(b"Bearer".as_slice())) == (replied.status == 401);
    written.then_some(reason)
}

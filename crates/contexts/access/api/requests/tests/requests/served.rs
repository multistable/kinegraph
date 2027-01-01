// SPDX-License-Identifier: Apache-2.0
//! What the suites serve: planted calls, a listed and a signed credential of each role for one space and for every space, and a reply checked as a problem; a reply is read, and a request judged within the listener's bounds, as `replied` says.

use std::collections::BTreeSet;
use std::net::{Ipv4Addr, SocketAddr};

use access::{Permission, Role, Space};
use http_body_util::Full;
use hyper::Request;
use hyper::body::{Body, Bytes};
use hyper::header::{CONTENT_TYPE, HeaderValue, WWW_AUTHENTICATE};
use identity_provider_keys::IdentityProviderKeys;
use kinegraph_requests::{
    Admitted, Call, Calls, InSpace, Judge, Judged, Method, Outside, WHOAMI, answer_whoami, json,
    problem,
};
use output::{Context, Reason};
use principals::{
    ClaimValue, Gate, Gives, IdentityProvider, IdentityProviders, Listed, ListedCredential, Mode,
    OwnAddresses, Proof, RoleGiven, Signed, SpaceGiven, Spaces,
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::answering::Answering;
use crate::jws::{NOW, compact, now};
use crate::keys;
use crate::replied::{BOUNDS, Replied, on_one_thread, replied};

/// The most bytes of a planted call's body.
pub(crate) const PLANTED: usize = 1_024;

/// The port that the suites' server listens on.
pub(crate) const PORT: u16 = 5463;

/// The space that the credentials for one space are for.
pub(crate) const OWN: &str = "north";

/// Another space.
pub(crate) const OTHER: &str = "south";

/// What the suites' program answers a call outside every space by. A call in a space is answered by the permission that it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Planted {
    /// The server's metrics, which need `read`.
    Metrics,
    /// access's own call.
    Whoami,
}

/// The judge of the suites' calls.
pub(crate) type Judging = Judge<Permission, Planted, keys::Answering>;

/// Returns the address of the planted call that needs `permission`, in `space`. Each planted call is named for the permission that it needs.
pub(crate) fn address(space: &str, permission: Permission) -> String {
    format!("/v1/spaces/{space}/runs/{}", permission.name())
}

/// Returns the calls: one in a space for each permission, the metrics, and `whoami`.
pub(crate) fn calls() -> Calls<Permission, Planted> {
    let in_space = Permission::ALL.iter().map(|&permission| {
        let route = InSpace {
            context: Context::Runs,
            call: permission.name(),
            permission,
        };
        (
            Call {
                route,
                body: PLANTED,
            },
            permission,
        )
    });
    let metrics = Call {
        route: Outside {
            method: Method::Get,
            path: "/metrics",
            permission: Some(Permission::Read),
        },
        body: PLANTED,
    };
    Calls::new(
        in_space,
        [(metrics, Planted::Metrics), (WHOAMI, Planted::Whoami)],
    )
}

/// Where a credential gives its role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    /// In [`OWN`] alone.
    Own,
    /// In every space.
    Every,
}

/// Returns the listed credential of `role` for `spaces`, of the listed form, which says whose it is: 43 characters for [`OWN`], and 64 for every space, whose first 43 are no credential.
pub(crate) fn credential(role: Role, spaces: For) -> String {
    match spaces {
        For::Own => format!("{:_<43}", format!("{}-{OWN}", role.name())),
        For::Every => format!("{:_<64}", format!("{}-every", role.name())),
    }
}

/// Returns the `Authorization` header that presents the listed credential of `role` for `spaces`.
pub(crate) fn bearer(role: Role, spaces: For) -> String {
    format!("Bearer {}", credential(role, spaces))
}

/// Returns the identity provider whose credentials give a role in `spaces`, by their claim `role`: in [`OWN`] by their claim `space`, or in every space.
fn provider(spaces: For) -> IdentityProvider {
    let (prefix, space) = match spaces {
        For::Own => ("own", SpaceGiven::Claim("space".to_owned())),
        For::Every => ("every", SpaceGiven::Same(Spaces::Every)),
    };
    let gives = Role::ALL.iter().map(|&role| Gives {
        value: ClaimValue::Text(role.name().to_owned()),
        role,
    });
    IdentityProvider {
        issuer: format!("https://{prefix}.example.com"),
        audience: "kinegraph".to_owned(),
        prefix: prefix.parse().unwrap(),
        name: IdentityProvider::NAME.to_owned(),
        required: Vec::new(),
        space,
        role: RoleGiven::Claim {
            claim: "role".to_owned(),
            gives: gives.collect(),
        },
    }
}

/// Says of a signature what its words are: it is proved where they are `signed`, its key's `kid` is not held where they are `no key`, its keys cannot be read where they are `unread`, and otherwise it is not proved.
pub(crate) fn said(signed: &Signed) -> Proof {
    match signed.signature.as_slice() {
        b"signed" => Proof::Proved { at: now() },
        b"no key" => Proof::NoSuchKey,
        b"unread" => Proof::Unread,
        _ => Proof::NotProved,
    }
}

/// The header of a credential that an identity provider of the suites signed.
pub(crate) const HEADER: &str = r#"{"alg":"ES256","kid":"first"}"#;

/// Returns the claims of a credential of `role` for `spaces` that an identity provider signed.
pub(crate) fn claims(role: Role, spaces: For) -> Value {
    json!({
        "iss": provider(spaces).issuer,
        "aud": ["kinegraph"],
        "sub": role.name(),
        "exp": NOW + 300,
        "iat": NOW,
        "space": OWN,
        "role": role.name(),
    })
}

/// Returns the `Authorization` header that presents a credential of `role` for `spaces` that an identity provider signed, by a signature of the words `signature`.
pub(crate) fn signed(role: Role, spaces: For, signature: &str) -> String {
    let claims = claims(role, spaces).to_string();
    format!("Bearer {}", compact(HEADER, &claims, signature))
}

/// Returns the `Authorization` headers that present the credentials of `role` for `spaces`: the listed one, and the one that an identity provider signed.
pub(crate) fn bearers(role: Role, spaces: For) -> [String; 2] {
    [bearer(role, spaces), signed(role, spaces, "signed")]
}

/// Returns what the suites' server knows of credentials in `mode`: it lists one of each role for [`OWN`] and for every space, and trusts an identity provider for each of the two.
pub(crate) fn gate(mode: Mode) -> Option<Gate> {
    let own: Space = OWN.parse().ok()?;
    let listed = Role::ALL.iter().flat_map(|&role| {
        [
            (For::Own, Spaces::One(own.clone())),
            (For::Every, Spaces::Every),
        ]
        .map(|(given, spaces)| ListedCredential {
            name: credential(role, given).trim_end_matches('_').to_owned(),
            role,
            spaces,
            sha256: Sha256::digest(credential(role, given).as_bytes()).into(),
        })
    });
    Some(Gate {
        listed: Listed::new(listed).ok()?,
        identity_providers: IdentityProviders::new([For::Own, For::Every].map(provider)).ok()?,
        mode,
    })
}

/// Returns the judge of [`calls`] in `mode`, by what [`gate`] knows, over keys that say what [`said`] does.
pub(crate) fn judge(mode: Mode) -> Option<Judging> {
    let keys: keys::Answering = keys::Answering(said);
    Some(Judge::new(calls(), gate(mode)?, BOUNDS).with_keys(keys))
}

/// Returns the judge of a server in production mode.
pub(crate) fn production() -> Option<Judging> {
    judge(Mode::Production)
}

/// Returns the mode of a server in development on `127.0.0.1` and [`PORT`], which its settings say no address of.
pub(crate) fn developing() -> Mode {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    Mode::Development(OwnAddresses::local(address))
}

/// Returns the judge of a server in development mode.
pub(crate) fn development() -> Option<Judging> {
    judge(developing())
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

    /// Returns the request asked by `method` in place of its own.
    pub(crate) const fn by(mut self, method: &'static str) -> Self {
        self.method = method;
        self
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

/// Returns the reply to `asked`, judged by `judge` and answered as the suites' program answers it, with `deployed` for `whoami`; or none where the request is cut off.
pub(crate) fn served<K: IdentityProviderKeys>(
    judge: &Judge<Permission, Planted, K>,
    deployed: &Answering,
    asked: &Asked,
) -> Option<Replied> {
    served_with(judge, deployed, asked.request()?)
}

/// Returns the reply to `request`, judged by `judge` and answered as the suites' program answers it, with `deployed` for `whoami`; or none where the request is cut off.
pub(crate) fn served_with<K: IdentityProviderKeys, B: Body>(
    judge: &Judge<Permission, Planted, K>,
    deployed: &Answering,
    request: Request<B>,
) -> Option<Replied> {
    on_one_thread(async {
        let (head, body) = request.into_parts();
        let reply = match judge.judge(&head, body).await.ok()? {
            Judged::Refused(refusal) => problem(refusal),
            Judged::Admitted(Admitted::Outside {
                answered: Planted::Whoami,
                principal,
                body,
            }) => answer_whoami(&principal, &body, deployed).await,
            Judged::Admitted(Admitted::Outside {
                answered: Planted::Metrics,
                principal,
                body,
            }) => json(&json!({
                "principal": principal.name(),
                "space": null,
                "members": body.len(),
            })),
            Judged::Admitted(Admitted::InSpace {
                answered: _,
                principal,
                space,
                body,
            }) => json(&json!({
                "principal": principal.name(),
                "space": space.as_str(),
                "members": body.len(),
            })),
        };
        Some(replied(reply))
    })
}

/// Returns the reply to `asked` by the judge of a server in production mode, with no space deployed.
pub(crate) fn in_production(asked: &Asked) -> Option<Replied> {
    served(&production()?, &Answering::new(Ok(BTreeSet::new())), asked)
}

/// Returns the reply to `asked` by the judge of a server in development mode, with no space deployed.
pub(crate) fn as_dev(asked: &Asked) -> Option<Replied> {
    served(&development()?, &Answering::new(Ok(BTreeSet::new())), asked)
}

/// Returns the reason of a reply that is a problem as API §4 writes one, or none where it is not: as `application/problem+json`, with the seven members and no other, its reason's address, status, class, title and fix, details under its reason's keys alone, and `WWW-Authenticate: Bearer` where its status is 401 and nowhere else (the judge gives no 401 of the door's).
pub(crate) fn problem_of(replied: &Replied) -> Option<Reason> {
    let media = replied.headers.get(CONTENT_TYPE)?.to_str().ok()?;
    let value: Value = serde_json::from_slice(&replied.body).ok()?;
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

// SPDX-License-Identifier: Apache-2.0
//! The fifth step: a body's media type, then its length, then that it is one JSON object that nests no deeper than 256 (API §1, §3; bounds §1).

use std::collections::{BTreeSet, VecDeque};
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use access::{Permission, Role};
use hyper::Request;
use hyper::body::{Body, Bytes, Frame};
use output::Reason;
use serde_json::json;

use crate::served::{
    Asked, Deployed, For, OTHER, OWN, PLANTED, Replied, address, bearer, development, problem_of,
    production, served, served_with,
};

/// Returns the reply to `asked` by a server in development mode, asked with no credential and no `Origin`, with no space deployed.
fn as_dev(asked: &Asked) -> Option<Replied> {
    served(&development()?, &Deployed(Ok(BTreeSet::new())), asked)
}

/// Returns the reply to the planted call that needs `read`, asked in `north` with `body`.
fn read(body: impl Into<Vec<u8>>) -> Option<Replied> {
    as_dev(&Asked::post(&address(OWN, Permission::Read)).body(body))
}

/// Returns the details of a reply that is `malformed`, as `at`, `expected` and `found`, or none where it is not.
fn malformed(replied: &Replied) -> Option<(String, String, String)> {
    if problem_of(replied)? != Reason::Malformed {
        return None;
    }
    let details = replied.json()?.get("details")?.clone();
    let text = |key: &str| Some(details.get(key)?.as_str()?.to_owned());
    Some((text("at")?, text("expected")?, text("found")?))
}

/// Returns a body that nests `depth` deep: an object whose member holds arrays inside each other.
fn nested(depth: usize) -> String {
    let inner = depth.saturating_sub(1);
    format!("{{\"a\":{}{}}}", "[".repeat(inner), "]".repeat(inner))
}

/// A body that names JSON, or names no media type, is read, and one that names another is `unsupported_media_type`.
///
/// Scenario: a body `{}` is sent with no `Content-Type`, and with `application/json`, `application/json; charset=utf-8`, `Application/JSON`, `application/merge-patch+json`; then with `text/plain`, `application/jsonx`, `+json` and `application/json+xml`.
///
/// Expected behavior:
/// - the first five pass;
/// - the last four are `unsupported_media_type`.
#[test]
fn a_body_that_names_json_or_nothing_is_read() {
    let asked = Asked::post(&address(OWN, Permission::Read)).body("{}");
    assert_eq!(as_dev(&asked).unwrap().status, 200);

    for media in [
        "application/json",
        "application/json; charset=utf-8",
        "Application/JSON",
        "application/merge-patch+json",
    ] {
        let replied = as_dev(&asked.clone().with("content-type", media)).unwrap();
        assert_eq!(replied.status, 200, "{media}");
    }
    for media in [
        "text/plain",
        "application/jsonx",
        "+json",
        "application/json+xml",
    ] {
        let replied = as_dev(&asked.clone().with("content-type", media)).unwrap();
        assert_eq!(
            problem_of(&replied),
            Some(Reason::UnsupportedMediaType),
            "{media}"
        );
    }
}

/// A body is read to its call's bound and no further, whether it declares its length or not; `whoami` takes 2,097,152 bytes.
///
/// Scenario: `whoami` is sent an object of spaces of exactly 2,097,152 bytes, one of a byte more, and an empty body that declares 2,097,153 bytes; a planted call whose bound is 1,024 is sent an object of 1,025 bytes.
///
/// Expected behavior:
/// - the first is answered;
/// - the others are `too_large`, each with its call's bound.
#[test]
fn a_body_is_read_to_its_calls_bound() {
    let object = |length: usize| format!("{{{}}}", " ".repeat(length - 2));
    let whoami = |body: String| Asked::post("/v1/access/whoami").body(body);
    let limit = |replied: &Replied| replied.json().unwrap()["details"]["limit_bytes"].clone();

    assert_eq!(as_dev(&whoami(object(2_097_152))).unwrap().status, 200);

    let over = as_dev(&whoami(object(2_097_153))).unwrap();
    assert_eq!(problem_of(&over), Some(Reason::TooLarge));
    assert_eq!(limit(&over), json!(2_097_152));

    let declared = as_dev(&whoami(String::new()).with("content-length", "2097153")).unwrap();
    assert_eq!(declared, over);

    let planted = read(object(PLANTED + 1)).unwrap();
    assert_eq!(problem_of(&planted), Some(Reason::TooLarge));
    assert_eq!(limit(&planted), json!(PLANTED));
}

/// A body that nests 256 deep is read, and one that nests 257 deep is `malformed` as a whole, found as its first byte that is no space says; brackets inside a text are no nesting.
///
/// Scenario: a planted call is sent an object that nests 256 deep, one that nests 257 deep, an array that nests 300 deep after the four spaces of JSON, `1` before 300 opening brackets, the same array after a form feed and after a vertical tab, which JSON does not take as spaces, and an object whose one member is a text of 400 opening brackets and braces among escaped quotes.
///
/// Expected behavior:
/// - the first and the last pass, with one member;
/// - the others are `malformed` at the whole body, which was expected to nest no deeper than 256, and were found an object, an array, `not JSON`, `not JSON` and `not JSON`.
#[test]
fn a_body_nests_no_deeper_than_256() {
    let expected = "a JSON object that nests no deeper than 256";

    let deepest = read(nested(256)).unwrap();
    assert_eq!(deepest.json().unwrap()["members"], json!(1));
    assert_eq!(
        malformed(&read(nested(257)).unwrap()),
        Some((String::new(), expected.to_owned(), "object".to_owned()))
    );
    let array = "[".repeat(300) + &"]".repeat(300);
    for (body, found) in [
        (format!(" \n\t\r{array}"), "array"),
        (format!("1{}", "[".repeat(300)), "not JSON"),
        (format!("\u{c}{array}"), "not JSON"),
        (format!("\u{b}{array}"), "not JSON"),
    ] {
        assert_eq!(
            malformed(&read(body.clone()).unwrap()),
            Some((String::new(), expected.to_owned(), found.to_owned())),
            "{}",
            body.get(..8).unwrap_or_default()
        );
    }

    let text = read(format!("{{\"a\":\"{}\"}}", "[{\\\"".repeat(200))).unwrap();
    assert_eq!(text.json().unwrap()["members"], json!(1));
}

/// An empty body is an empty object, and a body that is not JSON or is no object is `malformed` as a whole, with the kind that was found.
///
/// Scenario: a planted call is sent an empty body; then `[]`, `"x"`, `1`, `true`, `null`, a body cut short, one with more after its object, and one with bytes that are not UTF-8 in a text.
///
/// Expected behavior:
/// - the empty body passes, with no member;
/// - each other is `malformed` at the whole body, expected a JSON object, found its kind, or `not JSON` for the last three.
#[test]
fn a_body_is_one_json_object() {
    assert_eq!(read("").unwrap().json().unwrap()["members"], json!(0));

    for (body, found) in [
        (b"[]".to_vec(), "array"),
        (b"\"x\"".to_vec(), "string"),
        (b"1".to_vec(), "number"),
        (b"true".to_vec(), "boolean"),
        (b"null".to_vec(), "null"),
        (b"{\"a\":".to_vec(), "not JSON"),
        (b"{} {}".to_vec(), "not JSON"),
        (b"{\"a\":\"\xff\"}".to_vec(), "not JSON"),
    ] {
        assert_eq!(
            malformed(&read(body.clone()).unwrap()),
            Some((String::new(), "a JSON object".to_owned(), found.to_owned())),
            "{}",
            String::from_utf8_lossy(&body)
        );
    }
}

/// A body that comes in frames, and records whether it was read to its end.
struct Recording {
    /// The frames still to come.
    frames: VecDeque<Bytes>,
    /// Whether it was read to its end.
    ended: Arc<AtomicBool>,
}

impl Body for Recording {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let frame = self.frames.pop_front();
        if frame.is_none() {
            self.ended.store(true, Ordering::Relaxed);
        }
        Poll::Ready(frame.map(|frame| Ok(Frame::data(frame))))
    }
}

/// A request refused before its body is read has its body read off to its end, and its body changes nothing of the reply: the body would be `malformed`, and the reply says the earlier step's reason.
///
/// Scenario: a server in production mode is sent, with a body that is not JSON and comes in three frames, a request with no credential, one to a route that is not there, one to another space, one that needs `deploy` with a viewer's credential, and one whose `Content-Type` is `text/plain`.
///
/// Expected behavior:
/// - each is refused with its own step's reason: `unauthenticated`, `unknown_route`, `not_found`, `forbidden` and `unsupported_media_type`;
/// - each body was read to its end.
#[test]
fn a_refused_requests_body_is_read_off_and_changes_nothing_of_the_reply() {
    let judge = production().unwrap();
    let viewer = bearer(Role::Viewer, For::Own);
    let asked = [
        (
            address(OWN, Permission::Read),
            None,
            None,
            Reason::Unauthenticated,
        ),
        (
            format!("/v1/spaces/{OWN}/runs/nothing"),
            Some(&viewer),
            None,
            Reason::UnknownRoute,
        ),
        (
            address(OTHER, Permission::Read),
            Some(&viewer),
            None,
            Reason::NotFound,
        ),
        (
            address(OWN, Permission::Deploy),
            Some(&viewer),
            None,
            Reason::Forbidden,
        ),
        (
            address(OWN, Permission::Read),
            Some(&viewer),
            Some("text/plain"),
            Reason::UnsupportedMediaType,
        ),
    ];

    for (path, authorization, media, reason) in asked {
        let ended = Arc::new(AtomicBool::new(false));
        let body = Recording {
            frames: VecDeque::from([
                Bytes::from_static(b"{\"a\":"),
                Bytes::from_static(b" [1, "),
                Bytes::from_static(b"no"),
            ]),
            ended: Arc::clone(&ended),
        };
        let mut request = Request::builder().method("POST").uri(&path);
        if let Some(authorization) = authorization {
            request = request.header("authorization", authorization);
        }
        if let Some(media) = media {
            request = request.header("content-type", media);
        }
        let replied = served_with(
            &judge,
            &Deployed(Ok(BTreeSet::new())),
            request.body(body).unwrap(),
        )
        .unwrap();

        assert_eq!(problem_of(&replied), Some(reason), "{path}");
        assert!(ended.load(Ordering::Relaxed), "{path}");
    }
}

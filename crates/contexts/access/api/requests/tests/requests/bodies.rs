// SPDX-License-Identifier: Apache-2.0
//! The fifth step: a body's media type, then its length, then that it is one JSON object that nests no deeper than 256, then that no object in it names a key twice (API §1, §3; bounds §1).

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

use crate::answering::Answering;
use crate::served::{
    Asked, For, OTHER, OWN, PLANTED, Replied, address, as_dev, bearer, problem_of, production,
    served_with,
};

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

/// A body that nests 256 deep, the page's bound, is read, and one that nests 257 deep is `malformed` as a whole, found as its first byte that is no space says.
///
/// Scenario: a planted call is sent an object that nests 256 deep, one that nests 257 deep, an array that nests 300 deep after the four spaces of JSON, `1` before 300 opening brackets, and the same array after a form feed and after a vertical tab, which JSON does not take as spaces.
///
/// Expected behavior:
/// - the first passes, with one member;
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

/// A body in which an object names a key twice is `malformed` at the first key whose second naming comes first in the text, found as the value of that naming; keys are compared as they read unescaped.
///
/// Scenario: a planted call is sent bodies that name a key twice, most with more after it: at the top, as a text; inside a nested object, as null; inside an object of a list, as a list; as `a` and as `\u0061`, the second an object; as a key that holds `/` and `~`, as a number; as `a` at the top whose second naming holds an object that names `b` twice; as `r` at the top, around an object that names `q` twice; and as `k` in an object 256 deep, the bound, under `a` and 254 lists.
///
/// Expected behavior:
/// - each is `malformed`, expected a key that its object names once;
/// - at `/a` found a string, `/o/b` null, `/l/1/c` an array, `/a` an object, `/x~1y~0z` a number, `/a` an object, `/p/q` a number, and `/a`, then `/0` 254 times, then `/k`, a number.
#[test]
fn a_body_that_names_a_key_twice_in_one_object_is_malformed() {
    for (body, at, found) in [
        (r#"{"a": 1, "a": "x", "z": 0}"#, "/a", "string"),
        (r#"{"o": {"b": true, "b": null}, "z": 0}"#, "/o/b", "null"),
        (r#"{"l": [{}, {"c": 1, "c": [1]}, 2]}"#, "/l/1/c", "array"),
        (r#"{"a": 1, "\u0061": {}}"#, "/a", "object"),
        (r#"{"x/y~z": 1, "x/y~z": 2}"#, "/x~1y~0z", "number"),
        (r#"{"a": 1, "a": {"b": 1, "b": 2}}"#, "/a", "object"),
        (
            r#"{"r": 1, "p": {"q": 1, "q": 2}, "r": 2}"#,
            "/p/q",
            "number",
        ),
    ] {
        assert_eq!(
            malformed(&read(body).unwrap()),
            Some((
                at.to_owned(),
                "a key that its object names once".to_owned(),
                found.to_owned()
            )),
            "{body}"
        );
    }
    let deepest = format!(
        "{{\"a\":{}{{\"k\":1,\"k\":2}}{}}}",
        "[".repeat(254),
        "]".repeat(254)
    );
    assert_eq!(
        malformed(&read(deepest).unwrap()),
        Some((
            format!("/a{}/k", "/0".repeat(254)),
            "a key that its object names once".to_owned(),
            "number".to_owned()
        ))
    );
}

/// A key is named once in each object that names it, so the same key in two objects is read.
///
/// Scenario: a planted call is sent an object whose members `a` and `b` each name `k`, and whose member `k` is a list of two objects that each name `k`.
///
/// Expected behavior:
/// - it passes, with three members.
#[test]
fn the_same_key_in_two_objects_is_read() {
    let body = r#"{"a": {"k": 1}, "b": {"k": 2}, "k": [{"k": 1}, {"k": 2}]}"#;

    assert_eq!(read(body).unwrap().json().unwrap()["members"], json!(3));
}

/// A body that is not JSON, nests deeper than its bound, or is no object, is said so before any key named twice in it.
///
/// Scenario: a planted call is sent a body that names `a` twice and is cut short, an object that names `a` twice with an empty object after it, an object that names `a` twice and nests 257 deep, and a list of an object that names `a` twice.
///
/// Expected behavior:
/// - the first two are `malformed` at the whole body, expected a JSON object, found `not JSON`;
/// - the third is `malformed` at the whole body, expected to nest no deeper than 256, found an object;
/// - the fourth, no object, is `malformed` at the whole body, expected a JSON object, found an array.
#[test]
fn a_body_not_taken_as_a_whole_is_said_so_before_a_key_named_twice() {
    let deep = nested(257).replacen('{', r#"{"a": 1, "a": 2, "#, 1);

    assert_eq!(
        malformed(&read(r#"{"a": 1, "a": 2"#).unwrap()),
        Some((
            String::new(),
            "a JSON object".to_owned(),
            "not JSON".to_owned()
        ))
    );
    assert_eq!(
        malformed(&read(r#"{"a": 1, "a": 2} {}"#).unwrap()),
        Some((
            String::new(),
            "a JSON object".to_owned(),
            "not JSON".to_owned()
        ))
    );
    assert_eq!(
        malformed(&read(deep).unwrap()),
        Some((
            String::new(),
            "a JSON object that nests no deeper than 256".to_owned(),
            "object".to_owned()
        ))
    );
    assert_eq!(
        malformed(&read(r#"[{"a": 1, "a": 2}]"#).unwrap()),
        Some((
            String::new(),
            "a JSON object".to_owned(),
            "array".to_owned()
        ))
    );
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
            &Answering::new(Ok(BTreeSet::new())),
            request.body(body).unwrap(),
        )
        .unwrap();

        assert_eq!(problem_of(&replied), Some(reason), "{path}");
        assert!(ended.load(Ordering::Relaxed), "{path}");
    }
}

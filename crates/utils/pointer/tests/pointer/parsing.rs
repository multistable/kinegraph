// SPDX-License-Identifier: Apache-2.0
//! The parse reads what RFC 6901 writes and nothing else, and says why it refuses a text.

use kinegraph_pointer::{NotAPointer, Pointer};

/// A text is read where it is empty, or is steps each led by `/` in which `~` is followed by `0` or `1`, empty steps among them.
///
/// Scenario: the empty text, `/`, `//`, `/a/`, `/~0~1/~1~0` and `/é~0` are parsed.
///
/// Expected behavior:
/// - each is read, and is written as the text it was read from.
#[test]
fn a_text_that_the_rfc_writes_is_read() {
    for text in ["", "/", "//", "/a/", "/~0~1/~1~0", "/é~0"] {
        let pointer: Pointer = text.parse().unwrap();
        assert_eq!(pointer.as_str(), text);
    }
}

/// A text that is not empty and does not start with `/` is refused as such, whatever follows.
///
/// Scenario: `a`, `foo/bar`, ` /`, `~0` and `0` are parsed.
///
/// Expected behavior:
/// - each is refused with `NoSlash`.
#[test]
fn a_text_that_does_not_start_with_a_slash_is_refused() {
    for text in ["a", "foo/bar", " /", "~0", "0"] {
        assert_eq!(text.parse::<Pointer>(), Err(NotAPointer::NoSlash), "{text}");
    }
}

/// A `~` that is followed by neither `0` nor `1` is refused, by its byte, counted from 0, the first of them where there are several.
///
/// Scenario: `/~`, `/~2`, `/a~b`, `/é~x`, `/~0~`, `/a/~~1` and `/~1/~/~3` are parsed.
///
/// Expected behavior:
/// - each is refused with `Tilde`, at the byte of its first `~` that escapes nothing: 1, 1, 2, 3, 3, 3 and 4.
#[test]
fn a_tilde_that_escapes_nothing_is_refused_at_its_byte() {
    let refused = [
        ("/~", 1),
        ("/~2", 1),
        ("/a~b", 2),
        ("/é~x", 3),
        ("/~0~", 3),
        ("/a/~~1", 3),
        ("/~1/~/~3", 4),
    ];
    for (text, offset) in refused {
        assert_eq!(
            text.parse::<Pointer>(),
            Err(NotAPointer::Tilde { offset }),
            "{text}"
        );
    }
}

/// The lenient reading takes each step as the parse does, reads a `~` that escapes nothing as
/// itself with the character after it, and holds the RFC's text of the steps.
///
/// Scenario: `/$defs/a~b/type`, `/~`, `/~0~1/~2`, `/~~0`, `/~~1`, `/~01`, the empty text, `/`
/// and `a/b` are read leniently.
///
/// Expected behavior:
/// - they hold `/$defs/a~0b/type`, `/~0`, `/~0~1/~02`, `/~0~00`, `/~0~01`, `/~01`, the empty
///   text, `/` and `/b`;
/// - a text that the parse reads is read alike: `/~0~1` holds itself.
#[test]
fn the_lenient_reading_takes_a_tilde_that_escapes_nothing_as_itself() {
    let read = [
        ("/$defs/a~b/type", "/$defs/a~0b/type"),
        ("/~", "/~0"),
        ("/~0~1/~2", "/~0~1/~02"),
        ("/~~0", "/~0~00"),
        ("/~~1", "/~0~01"),
        ("/~01", "/~01"),
        ("", ""),
        ("/", "/"),
        ("a/b", "/b"),
        ("/~0~1", "/~0~1"),
    ];
    for (text, held) in read {
        assert_eq!(Pointer::read_leniently(text).as_str(), held, "{text}");
    }
    let parsed: Pointer = "/~0~1".parse().unwrap();
    assert_eq!(Pointer::read_leniently("/~0~1"), parsed);
}

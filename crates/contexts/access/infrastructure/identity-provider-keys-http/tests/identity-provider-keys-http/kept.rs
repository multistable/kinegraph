// SPDX-License-Identifier: Apache-2.0
//! When keys are read, how long they count, and who waits for a read (principals §2.1).

use std::net::TcpListener;
use std::sync::mpsc::channel;

use at_once::at_once;
use identity_provider_keys::IdentityProviderKeys as _;
use kinegraph_principals::Proof;

use crate::arranged::{Arranged, Moved, gives, proved, signed, stopped};
use crate::giving::{Giving, reply};
use crate::signing::Signing;

/// Keys are read when a credential first needs one, and again for one that needs one once they are five minutes old.
///
/// Scenario: an adapter is made over a server of one key; what the key signed is asked at the beginning, a second before the five minutes are over and as they are over, and a second before five more are over.
///
/// Expected behavior:
/// - each is proved;
/// - the server is asked nothing before the first, once by it, once more as the five minutes are over, and no more.
#[test]
fn keys_are_read_when_first_needed_and_again_once_they_are_five_minutes_old() {
    let key = Signing::new();
    let (signed, reply) = (signed(&key, "first"), gives(&[key.public("first")]));
    let giving = Giving::replying(move |_| reply.clone());
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());
    assert_eq!(giving.asked().len(), 0);

    for (seconds, asked) in [(0, 1), (299, 1), (300, 2), (599, 2)] {
        assert_eq!(arranged.at(seconds, &signed), proved(seconds));
        assert_eq!(giving.asked().len(), asked, "{seconds}");
    }
}

/// An age is counted from the beginning of a read, however long the read takes: that of the keys that are held, and that of the last read.
///
/// Scenario: a server gives a key, and moves the clock on by ten seconds before each reply. What the key signed is asked at the beginning, a second before five minutes have gone by since, and as they have; then, by a `kid` that no key has, a second before a minute has gone by since that, and as it has.
///
/// Expected behavior:
/// - what the key signed is proved each time, and the other is no such key;
/// - the server is asked once at the beginning, again as the five minutes are over, and again as the minute is.
#[test]
fn an_age_is_counted_from_the_beginning_of_a_read() {
    let key = Signing::new();
    let (signed, reply) = (signed(&key, "first"), gives(&[key.public("first")]));
    let clock = Moved::new();
    let moving = clock.clone();
    let giving = Giving::replying(move |before| {
        moving.to([10, 310, 370][before]);
        reply.clone()
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], clock);
    let mut made_up = signed.clone();
    made_up.kid = "made up".to_owned();

    for (seconds, signed, expected, asked) in [
        (0, &signed, proved(10), 1),
        (299, &signed, proved(299), 1),
        (300, &signed, proved(310), 2),
        (359, &made_up, Proof::NoSuchKey, 2),
        (360, &made_up, Proof::NoSuchKey, 3),
    ] {
        assert_eq!(arranged.at(seconds, signed), expected, "{seconds}");
        assert_eq!(giving.asked().len(), asked, "{seconds}");
    }
}

/// A `kid` that the keys do not hold has them read again, and never twice within a minute: a key that an identity provider has just begun to sign with is found, and made-up ones read nothing more.
///
/// Scenario: a server gives one key at first and a second beside it from its second reply on; what the second signed is asked at the beginning, 59 seconds after and a minute after; then, in that minute, ten others by `kid`s that no key has; then one of those a minute after the last read.
///
/// Expected behavior:
/// - the second's is no such key until the minute is over, and is then proved;
/// - the ten are no such key, and the server was asked twice by then;
/// - it is asked a third time by the last.
#[test]
fn a_kid_that_is_not_held_has_the_keys_read_again_once_a_minute_at_most() {
    let (first, second) = (Signing::new(), Signing::new());
    let by_second = signed(&second, "second");
    let giving = Giving::replying(move |before| match before {
        0 => gives(&[first.public("first")]),
        _ => gives(&[first.public("first"), second.public("second")]),
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());
    let made_up = |number: u32| {
        let mut signed = by_second.clone();
        signed.kid = format!("made up {number}");
        signed
    };

    assert_eq!(arranged.at(0, &by_second), Proof::NoSuchKey);
    assert_eq!(arranged.at(59, &by_second), Proof::NoSuchKey);
    assert_eq!(giving.asked().len(), 1);
    assert_eq!(arranged.at(60, &by_second), proved(60));
    for number in 0..10 {
        assert_eq!(arranged.at(119, &made_up(number)), Proof::NoSuchKey);
    }
    assert_eq!(giving.asked().len(), 2);
    assert_eq!(arranged.at(120, &made_up(10)), Proof::NoSuchKey);
    assert_eq!(giving.asked().len(), 3);
}

/// While keys cannot be read again, those that are held count for an hour from when they were read, and then no more; the next read that gives some begins again.
///
/// Scenario: a server gives a key, then fails three reads with status 503, and then gives it again; what the key signed is asked at the beginning, after five minutes and half a minute after that; a second before the hour is over, as it is over, and a minute after the first of these; and then a minute later, and a second before five minutes more are over.
///
/// Expected behavior:
/// - it is proved until the hour is over, then its keys cannot be read, and from the next read that gives them it is proved again;
/// - a call within a minute of the last read asks the server nothing, whether that read gave keys or not.
#[test]
fn keys_that_cannot_be_read_again_count_for_an_hour() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let giving = Giving::replying(move |before| match before {
        1..=3 => reply("503 Service Unavailable", &[], ""),
        _ => gives(&[key.public("first")]),
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());

    for (seconds, expected, asked) in [
        (0, proved(0), 1),
        (300, proved(300), 2),
        (330, proved(330), 2),
        (3_599, proved(3_599), 3),
        (3_600, Proof::Unread, 3),
        (3_659, Proof::Unread, 4),
        (3_719, proved(3_719), 5),
        (4_018, proved(4_018), 5),
    ] {
        assert_eq!(arranged.at(seconds, &signed), expected, "{seconds}");
        assert_eq!(giving.asked().len(), asked, "{seconds}");
    }
}

/// The hour of keys is judged once the read that a call waits for has ended, and not as the call came: a read that fails past the hour leaves no key that counts.
///
/// Scenario: a server gives a key, and at its second request moves the clock to a second past the hour and replies with status 503; what the key signed is asked at the beginning, and a second before the hour is over.
///
/// Expected behavior:
/// - it is proved at the beginning, and then its keys cannot be read;
/// - the server was asked twice.
#[test]
fn the_hour_of_keys_is_judged_once_the_read_has_ended() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let clock = Moved::new();
    let moving = clock.clone();
    let giving = Giving::replying(move |before| {
        if before == 0 {
            return gives(&[key.public("first")]);
        }
        moving.to(3_601);
        reply("503 Service Unavailable", &[], "")
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], clock);

    assert_eq!(arranged.at(0, &signed), proved(0));
    assert_eq!(arranged.at(3_599, &signed), Proof::Unread);
    assert_eq!(giving.asked().len(), 2);
}

/// Where a reply gives no set of keys, or gives more than 64 KiB, none is read: not one of another status, whatever it holds, a redirect among them, whose place is not asked.
///
/// Scenario: servers give, for a key's document: the document padded to 64 KiB, and to one byte more; the document with status 404, and with status 302 and another path of the same server; a text that is no JSON, a list, and an object whose `keys` is no list. What the key signed is asked of each, and then once more.
///
/// Expected behavior:
/// - the first is proved, and the keys of each of the others cannot be read;
/// - each server was asked once, at the path that the settings name.
#[test]
fn a_reply_that_gives_no_set_of_keys_within_its_bound_gives_none() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let document = format!("{{\"keys\":[{}]}}", key.public("first"));
    let padded = |bytes: usize| document.clone() + &" ".repeat(bytes - document.len());
    let elsewhere = [("location", "/elsewhere")];

    for (given, expected) in [
        (reply("200 OK", &[], &padded(65_536)), proved(0)),
        (reply("200 OK", &[], &padded(65_537)), Proof::Unread),
        (reply("404 Not Found", &[], &document), Proof::Unread),
        (reply("302 Found", &elsewhere, &document), Proof::Unread),
        (reply("200 OK", &[], "no JSON"), Proof::Unread),
        (reply("200 OK", &[], "[]"), Proof::Unread),
        (reply("200 OK", &[], r#"{"keys":{}}"#), Proof::Unread),
    ] {
        let said = String::from_utf8_lossy(&given[..40]).into_owned();
        let giving = Giving::replying(move |_| given.clone());
        let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());

        assert_eq!(arranged.at(0, &signed), expected, "{said}");
        assert_eq!(arranged.at(0, &signed), expected, "{said}");

        let asked = giving.asked();
        assert_eq!(asked.len(), 1, "{said}");
        assert!(asked[0].starts_with("GET /keys HTTP/1.1\r\n"), "{asked:?}");
    }
}

/// A read is waited for five seconds and no longer.
///
/// Scenario: with tokio's clock stopped, so that time passes only while a call waits, what a key signed is asked of an identity provider whose server takes connections and never answers.
///
/// Expected behavior:
/// - its keys cannot be read, after five seconds of the stopped clock.
#[test]
fn a_read_is_waited_for_five_seconds() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let places = [("ci", silent.local_addr().unwrap(), "/keys")];
    let arranged = Arranged::of(&places, Moved::new());
    let signed = signed(&Signing::new(), "first");

    let waited = stopped().block_on(async {
        let started = tokio::time::Instant::now();
        let proof = arranged.adapter.proof(&signed).await;
        (proof, started.elapsed().as_secs())
    });

    assert_eq!(waited, (Proof::Unread, 5));
}

/// One read is in flight at a time, and the calls that need it share it; a caller that leaves ends it for no other.
///
/// Scenario: a server holds its first reply until the test lets it go. A call asks what a key signed and leaves as it begins to wait; two others ask the same, and the reply is let go as they wait.
///
/// Expected behavior:
/// - the first has no answer, and the two others are proved;
/// - the server was asked once.
#[test]
fn calls_that_need_a_read_share_the_one_in_flight() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let (let_go, held) = channel::<()>();
    let giving = Giving::replying(move |_| {
        held.recv().unwrap();
        gives(&[key.public("first")])
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());

    let (left, shared) = arranged.runtime.block_on(async {
        let left = at_once(arranged.adapter.proof(&signed));
        let waiting = [(); 2].map(|()| {
            let (adapter, signed) = (arranged.adapter.clone(), signed.clone());
            tokio::spawn(async move { adapter.proof(&signed).await })
        });
        // Each of the two is polled, and waits, before this task is again.
        tokio::task::yield_now().await;
        let_go.send(()).unwrap();
        let [one, two] = waiting;
        (left, [one.await.unwrap(), two.await.unwrap()])
    });

    assert_eq!(left, None);
    assert_eq!(shared, [proved(0); 2]);
    assert_eq!(giving.asked().len(), 1);
}

/// A call whose key is held and fresh waits for no read, whoever began one: a caller with a made-up `kid` holds up no other.
///
/// Scenario: a server gives a key, and holds its second reply for good; a minute after the first read, a call asks by a `kid` that no key has, and waits; then a call asks what the key signed.
///
/// Expected behavior:
/// - the first has no answer as the second is proved, at once.
#[test]
fn a_call_whose_key_is_held_and_fresh_waits_for_no_read() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let (_held_for_good, held) = channel::<()>();
    let giving = Giving::replying(move |before| {
        if before > 0 {
            let _ended = held.recv();
        }
        gives(&[key.public("first")])
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());
    let mut made_up = signed.clone();
    made_up.kid = "made up".to_owned();
    assert_eq!(arranged.at(0, &signed), proved(0));
    arranged.clock.to(60);

    let (waits, answered) = arranged.runtime.block_on(async {
        let waits = at_once(arranged.adapter.proof(&made_up));
        (waits, at_once(arranged.adapter.proof(&signed)))
    });

    assert_eq!((waits, answered), (None, Some(proved(60))));
}

/// Where the clock is set back to before the read of the keys that are held, their age begins again there: they are read again five minutes on, and not first when the clock has come back.
///
/// Scenario: a server gives a key, which is read at the beginning; the clock is set back by a day, and what the key signed is asked then, a second before five minutes have gone by since, and as they have.
///
/// Expected behavior:
/// - each is proved, and the server is asked again by the last alone.
#[test]
fn a_clock_that_is_set_back_has_the_keys_read_again_after_five_minutes() {
    let key = Signing::new();
    let (signed, reply) = (signed(&key, "first"), gives(&[key.public("first")]));
    let giving = Giving::replying(move |_| reply.clone());
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());
    let day = 86_400;
    assert_eq!(arranged.at(0, &signed), proved(0));

    for (back, asked) in [(day, 1), (day - 299, 1), (day - 300, 2)] {
        arranged.clock.back(back);
        let at = arranged.clock.now();

        let proof = arranged.runtime.block_on(arranged.adapter.proof(&signed));

        assert_eq!(proof, Proof::Proved { at });
        assert_eq!(giving.asked().len(), asked, "{back}");
    }
}

/// Where the clock is set back to before the last read and no keys are held, the minute since that read begins again there: they are read a minute on, and not first when the clock has come back.
///
/// Scenario: a server replies with status 503 at first, and gives a key from its second reply on; what the key signed is asked at the beginning; the clock is set back by a day, and it is asked then, a second before a minute has gone by since, and as it has.
///
/// Expected behavior:
/// - its keys cannot be read until the minute is over, and it is then proved;
/// - the server is asked again by the last alone.
#[test]
fn a_clock_that_is_set_back_with_no_keys_held_has_them_read_after_a_minute() {
    let key = Signing::new();
    let signed = signed(&key, "first");
    let giving = Giving::replying(move |before| match before {
        0 => reply("503 Service Unavailable", &[], ""),
        _ => gives(&[key.public("first")]),
    });
    let arranged = Arranged::of(&[("ci", giving.address(), "/keys")], Moved::new());
    let day = 86_400;
    assert_eq!(arranged.at(0, &signed), Proof::Unread);

    for back in [day, day - 59] {
        arranged.clock.back(back);

        let proof = arranged.runtime.block_on(arranged.adapter.proof(&signed));

        assert_eq!(proof, Proof::Unread, "{back}");
        assert_eq!(giving.asked().len(), 1, "{back}");
    }
    arranged.clock.back(day - 60);
    let at = arranged.clock.now();

    let proof = arranged.runtime.block_on(arranged.adapter.proof(&signed));

    assert_eq!(proof, Proof::Proved { at });
    assert_eq!(giving.asked().len(), 2);
}

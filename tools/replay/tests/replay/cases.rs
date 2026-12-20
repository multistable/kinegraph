// SPDX-License-Identifier: Apache-2.0
//! Cases of invented questions in the recorded form, each written by the code that writes the recorded cases, so that each id is the one its question gives there.

/// A case that returned.
pub(crate) const ADDS: &str = r#"{"id":"3/add/1519e2f276","call":"add","in":{"left":1,"right":2.5},"out":{"returned":3.5},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A case whose engine refused, with the refusal's wording beside it.
pub(crate) const REFUSES: &str = r#"{"id":"3/add/0d6f0be849","call":"add","in":{"left":1,"right":"two"},"out":{"refused":{"error":"NoSum"},"note":"no sum of a number and a text"},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A question whose text holds what a line must escape: a letter past ASCII, one past the first 65,536, quotes, a backslash, the control characters, and DEL.
pub(crate) const ESCAPES: &str = r#"{"id":"1/read/fe506cab60","call":"read","in":{"text":"caf\u00e9 \ud83d\ude00 \"q\" \\ \n\t\b\f\r \u007f \u0001 / </","empty":""},"out":{"returned":true},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A question whose numbers are written as Python writes them: a whole number past 2 to the 64th, a float with an exponent, a small one, zero below zero, and `2.0` beside `1`.
pub(crate) const NUMBERS: &str = r#"{"id":"2/weigh/4c7a0aca75","call":"weigh","in":{"whole":12345678901234567890123,"float":1e+16,"small":1.5e-07,"zero":-0.0,"list":[1,2.0,-3]},"out":{"returned":null},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A question with what JSON cannot say of two of its arguments, which its id covers.
pub(crate) const TYPED: &str = r#"{"id":"4/bind/a1a40aea4c","call":"bind","in":{"when":"2001-02-03T04:05:06+00:00","tags":["a","b"],"deep":{"z":1,"a":{"y":null,"b":false}}},"out":{"returned":{"ok":true}},"types":{"/in/when":"date-time","/in/tags":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A question with no argument, which was refused.
pub(crate) const NO_ARGUMENTS: &str = r#"{"id":"10/ask/1b8083d503","call":"ask","in":{},"out":{"refused":{"error":"Empty"},"note":"nothing was asked"},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A call that changed an argument it was handed: what it left stands beside what it returned.
pub(crate) const LEFT: &str = r#"{"id":"5/fire/a4a193f851","call":"fire","in":{"tokens":[1,2]},"out":{"returned":null,"left":{"tokens":[2]}},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of a whole number past 2 to the 53rd, typed as one.
pub(crate) const BIG: &str = r#"{"id":"6/count/37fc22bca2","call":"count","in":{"to":3},"out":{"returned":1152921504606846976},"types":{"/out/returned":"integer"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer that holds an instant and a span of the run's own clock, each fixed and marked as moving.
pub(crate) const STAMPED: &str = r#"{"id":"7/stamp/5ec258b7cb","call":"stamp","in":{"label":"dawn"},"out":{"returned":{"label":"dawn","at":"2000-01-01T00:00:00.000001+00:00","duration_ms":0}},"types":{},"moves":{"/out/returned/at":"time","/out/returned/duration_ms":"duration"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer that holds the question's id, and one that the run drew, numbered after it.
pub(crate) const DRAWN: &str = r#"{"id":"9/child/87aa13e484","call":"child","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":{"parent":"00000000-0000-4000-8000-000000000001","child":"00000000-0000-4000-8000-000000000002","note":"made"}},"types":{},"moves":{"/out/returned/child":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of a set whose members hold ids that the run drew, numbered in the order of the members.
pub(crate) const DRAWN_IN_A_SET: &str = r#"{"id":"9/children/7c43d79144","call":"children","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[{"id":"00000000-0000-4000-8000-000000000002","name":"alpha"},{"id":"00000000-0000-4000-8000-000000000003","name":"beta"}]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0/id":"id","/out/returned/1/id":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of a set, written in the order the run gave it.
pub(crate) const SET: &str = r#"{"id":"3/letters/8f629740c8","call":"letters","in":{"word":"bca"},"out":{"returned":["c","a","b"]},"types":{"/out/returned":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of a mapping keyed by arrays, written as pairs in the order the run gave them.
pub(crate) const PAIRS: &str = r#"{"id":"3/pair/d881de55cd","call":"pair","in":{"word":"ab"},"out":{"returned":[[["b",2],"y"],[["a",1],"x"]]},"types":{"/out/returned":"pairs"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of one of the two ids that the question holds.
pub(crate) const PICKED: &str = r#"{"id":"9/pick/3fa9e561e6","call":"pick","in":{"left":"00000000-0000-4000-8000-000000000001","right":"00000000-0000-4000-8000-000000000002"},"out":{"returned":"00000000-0000-4000-8000-000000000001"},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set of two sets, each written in the order the run gave it.
pub(crate) const NESTED: &str = r#"{"id":"3/groups/d2c80a3810","call":"groups","in":{"word":"abcd"},"out":{"returned":[["b","a"],["d","c"]]},"types":{"/out/returned":"set","/out/returned/0":"set","/out/returned/1":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of two ids that the run drew, outside a set, numbered in the order met.
pub(crate) const TWINS: &str = r#"{"id":"9/twins/2e0b07cbf1","call":"twins","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":["00000000-0000-4000-8000-000000000002","00000000-0000-4000-8000-000000000003"]},"types":{},"moves":{"/out/returned/0":"id","/out/returned/1":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer keyed by an id that the run drew, its name marked as moving.
pub(crate) const KEYED: &str = r#"{"id":"9/fired/6b8d5aa5df","call":"fired","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":{"00000000-0000-4000-8000-000000000002":"fired"}},"types":{},"moves":{"/out/returned/00000000-0000-4000-8000-000000000002":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set that holds an instant of the run's own clock, fixed and marked as moving.
pub(crate) const TIMED_SET: &str = r#"{"id":"7/stamps/2e12d69788","call":"stamps","in":{"label":"dawn"},"out":{"returned":["2000-01-01T00:00:00+00:00","b"]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer keyed by an instant of the run's own clock, its name marked as moving.
pub(crate) const TIMED_KEY: &str = r#"{"id":"7/firing/71adf50db2","call":"firing","in":{"label":"dawn"},"out":{"returned":{"2000-01-01T00:00:00+00:00":"fired"}},"types":{},"moves":{"/out/returned/2000-01-01T00:00:00+00:00":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A mapping written as pairs, as the recorded ones are: each key holds an id that the run drew, and each value an instant of its clock.
pub(crate) const PAIRED: &str = r#"{"id":"5/runs/14e034c452","call":"runs","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[[["agent","00000000-0000-4000-8000-000000000002"],{"started_at":"2000-01-01T00:00:00+00:00","note":"ran"}],[["agent","00000000-0000-4000-8000-000000000003"],{"started_at":"2000-01-01T00:00:01+00:00","note":"ran"}]]},"types":{"/out/returned":"pairs"},"moves":{"/out/returned/0/0/1":"id","/out/returned/0/1/started_at":"time","/out/returned/1/0/1":"id","/out/returned/1/1/started_at":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer of a set of the two ids that the question holds.
pub(crate) const BOTH: &str = r#"{"id":"9/both/a5bc6e1180","call":"both","in":{"left":"00000000-0000-4000-8000-000000000001","right":"00000000-0000-4000-8000-000000000002"},"out":{"returned":["00000000-0000-4000-8000-000000000002","00000000-0000-4000-8000-000000000001"]},"types":{"/out/returned":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set that holds an instant of the run's own clock beside a year, which the fixed instant ranks before and the run's own after.
pub(crate) const TIMED_BESIDE: &str = r#"{"id":"7/since/e9131ef6a9","call":"since","in":{"year":"2010"},"out":{"returned":["2000-01-01T00:00:00+00:00","2010"]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set of the two instants that the question holds, neither of the run's own.
pub(crate) const DATED: &str = r#"{"id":"7/dated/1615916e43","call":"dated","in":{"from":"2010-05-05T00:00:00+00:00","to":"2011-06-06T00:00:00+00:00"},"out":{"returned":["2011-06-06T00:00:00+00:00","2010-05-05T00:00:00+00:00"]},"types":{"/out/returned":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// An answer that names two ids that the run drew, then holds them in a set: the members of the set differ in those ids alone.
pub(crate) const NAMED_BEFORE: &str = r#"{"id":"9/named/812a6e70ab","call":"named","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":{"first":"00000000-0000-4000-8000-000000000002","second":"00000000-0000-4000-8000-000000000003","both":["00000000-0000-4000-8000-000000000002","00000000-0000-4000-8000-000000000003"]}},"types":{"/out/returned/both":"set"},"moves":{"/out/returned/both/0":"id","/out/returned/both/1":"id","/out/returned/first":"id","/out/returned/second":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set that holds an instant of the run's own clock, fixed and marked as moving, beside an instant that the question holds.
pub(crate) const CLOCKED_BESIDE: &str = r#"{"id":"7/after/28cb2a5bd2","call":"after","in":{"since":"2010-05-05T00:00:00+00:00"},"out":{"returned":["2000-01-01T00:00:00+00:00","2010-05-05T00:00:00+00:00"]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A mapping written as pairs whose values hold a span that the run measured, set to 0 and marked as moving, beside a note: each key holds an id that the run drew.
pub(crate) const SPANNED: &str = r#"{"id":"7/spans/81afbb4233","call":"spans","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[[["agent","00000000-0000-4000-8000-000000000002"],{"duration_ms":0,"note":"a"}],[["agent","00000000-0000-4000-8000-000000000003"],{"duration_ms":0,"note":"b"}]]},"types":{"/out/returned":"pairs"},"moves":{"/out/returned/0/0/1":"id","/out/returned/0/1/duration_ms":"duration","/out/returned/1/0/1":"id","/out/returned/1/1/duration_ms":"duration"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A mapping written as pairs, one of whose values is an id that the run drew.
pub(crate) const DRAWN_PAIRS: &str = r#"{"id":"9/lettered/d9e70c8a73","call":"lettered","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[["a","x"],["b","00000000-0000-4000-8000-000000000002"]]},"types":{"/out/returned":"pairs"},"moves":{"/out/returned/1/1":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set of one set, whose two members each hold an id that the run drew.
pub(crate) const SET_OF_A_SET: &str = r#"{"id":"9/grouped/7d37eb87ef","call":"grouped","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[["x:00000000-0000-4000-8000-000000000002","y:00000000-0000-4000-8000-000000000003"]]},"types":{"/out/returned":"set","/out/returned/0":"set"},"moves":{"/out/returned/0/0":"id","/out/returned/0/1":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set of two members of one key, one holding an id that the run drew and the other `zz`.
pub(crate) const ONE_KEY_TWICE: &str = r#"{"id":"9/keyed_twice/9fa30f0e54","call":"keyed_twice","in":{"parent":"00000000-0000-4000-8000-000000000001"},"out":{"returned":[["a","00000000-0000-4000-8000-000000000002"],["a","zz"]]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0/1":"id"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

/// A set of two members, each an instant of the run's own clock, fixed and marked as moving, beside one of the two ids that the question holds: the recorded instants rank the first id first.
pub(crate) const CLAIMED: &str = r#"{"id":"7/claimed/a338ecefae","call":"claimed","in":{"left":"00000000-0000-4000-8000-000000000001","right":"00000000-0000-4000-8000-000000000002"},"out":{"returned":[{"at":"2000-01-01T00:00:00.000001+00:00","of":"00000000-0000-4000-8000-000000000001"},{"at":"2000-01-01T00:00:00.000002+00:00","of":"00000000-0000-4000-8000-000000000002"}]},"types":{"/out/returned":"set"},"moves":{"/out/returned/0/at":"time","/out/returned/1/at":"time"},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

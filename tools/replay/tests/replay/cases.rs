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
pub(crate) const KINDS: &str = r#"{"id":"4/bind/a1a40aea4c","call":"bind","in":{"when":"2001-02-03T04:05:06+00:00","tags":["a","b"],"deep":{"z":1,"a":{"y":null,"b":false}}},"out":{"returned":{"ok":true}},"types":{"/in/when":"date-time","/in/tags":"set"},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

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

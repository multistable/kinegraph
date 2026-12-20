// SPDX-License-Identifier: Apache-2.0
//! Cases of invented questions in the recorded form, each written by the code that writes the recorded cases, so that each id is the one its question gives there.

/// A case that returned.
pub(crate) const ADDS: &str = r#"{"id":"3/add/1519e2f276","call":"add","in":{"left":1,"right":2.5},"out":{"returned":3.5},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A case whose engine refused, with the refusal's wording beside it.
pub(crate) const REFUSES: &str = r#"{"id":"3/add/0d6f0be849","call":"add","in":{"left":1,"right":"two"},"out":{"refused":{"error":"NoSum"},"note":"no sum of a number and a text"},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A call that changed an argument it was handed: what it left stands beside what it returned.
pub(crate) const LEFT: &str = r#"{"id":"5/fire/a4a193f851","call":"fire","in":{"tokens":[1,2]},"out":{"returned":null,"left":{"tokens":[2]}},"types":{},"moves":{},"test":{"name":"test_invented","summary":"An invented question.","scenario":"It is asked once.","expected":"Its answer."}}"#;

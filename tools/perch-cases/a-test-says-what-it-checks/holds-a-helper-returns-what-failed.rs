// SPDX-License-Identifier: Apache-2.0
// A case of the perch rule `a-test-says-what-it-checks`: holds.
// Why: the helper checks the outcome for each field and returns the fields that did not
// meet it, and the body asserts that it returns none, so the item is checked.
// No crate holds this file: perch reads it, and nothing builds it.

fn check(record: &[(&str, &str)]) -> Result<(), String> {
    for required in ["name", "version"] {
        if !record.iter().any(|(key, _)| *key == required) {
            return Err(format!("{required}: a required field is left out"));
        }
    }
    Ok(())
}

/// The fields of `fields` whose leaving out of `record` was not refused.
fn left_out(record: &[(&str, &str)], fields: &[&str]) -> Vec<String> {
    let mut passed = Vec::new();
    for field in fields {
        let without: Vec<_> = record.iter().copied().filter(|(key, _)| key != field).collect();
        if check(&without).is_ok() {
            passed.push((*field).to_owned());
        }
    }
    passed
}

/// A record without a required field is refused.
///
/// Scenario: a record that holds a name and a version, checked once with each of the two
/// left out.
///
/// Expected behavior:
/// - each of the two is refused.
#[test]
fn a_record_without_a_required_field_is_refused() {
    let record = [("name", "kit"), ("version", "1")];
    assert_eq!(left_out(&record, &["name", "version"]), Vec::<String>::new());
}

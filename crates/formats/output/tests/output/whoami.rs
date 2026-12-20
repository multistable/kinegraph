// SPDX-License-Identifier: Apache-2.0
//! What `whoami` answers, against the schema that the crate writes for it.

use std::collections::{BTreeMap, BTreeSet};

use access::{Role, Space, Whoami, WhoamiRole};
use serde_json::json;

use crate::schemas::{complaints_at, complaints_of_at};
use crate::space_texts::{ADMITTED, REFUSED};

/// Where the crate writes the schema of what `whoami` answers.
const SCHEMA: &str = "contracts/schemas/whoami.v1.json";

/// What `whoami` answers passes its schema, and the schema refuses a space that is not a name and a role that is none.
///
/// Scenario: the answer for a listed credential for one space, and the answer for the development identity with one space deployed, are written as JSON and validated against `contracts/schemas/whoami.v1.json`; then the first is planted with a space in upper case, a space of 64 characters, and the role `owner`.
///
/// Expected behavior:
/// - both answers pass;
/// - each planted answer has a complaint.
#[test]
fn what_whoami_answers_passes_its_schema() {
    let space: Space = "team-a".parse().unwrap();
    let listed = Whoami::Spaces {
        principal: "listed:ci".to_owned(),
        roles: BTreeMap::from([(space.clone(), Role::Worker)]),
    };
    let dev = Whoami::EverySpace {
        principal: "dev".to_owned(),
        role: WhoamiRole::Dev,
        deployed: BTreeSet::from([space]),
    };
    let listed = serde_json::to_value(listed).unwrap();

    assert_eq!(complaints_at(SCHEMA, &listed), Ok(Vec::new()));
    assert_eq!(
        complaints_at(SCHEMA, &serde_json::to_value(dev).unwrap()),
        Ok(Vec::new())
    );
    for (pointer, value) in [
        ("/spaces/0/space", json!("Team-A")),
        ("/spaces/0/space", json!("a".repeat(64))),
        ("/spaces/0/role", json!("owner")),
    ] {
        let mut planted = listed.clone();
        *planted.pointer_mut(pointer).unwrap() = value;
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
}

/// The parser of a space's name and the schema's pattern answer alike, over the same texts.
///
/// Scenario: each admitted and each refused text of `space_texts.rs` is read by the parser and validated against the definition `Space` of `contracts/schemas/whoami.v1.json`, read alone.
///
/// Expected behavior:
/// - each admitted text is a space, and passes the definition;
/// - each refused text is none, and has a complaint.
#[test]
fn the_parser_and_the_schema_admit_the_same_spaces() {
    let schema = |text: &str| complaints_of_at(SCHEMA, "Space", &json!(text)).unwrap();

    for text in ADMITTED {
        assert!(text.parse::<Space>().is_ok(), "{text:?}");
        assert_eq!(schema(text), Vec::<String>::new(), "{text:?}");
    }
    for text in REFUSED {
        assert!(text.parse::<Space>().is_err(), "{text:?}");
        assert_ne!(schema(text), Vec::<String>::new(), "{text:?}");
    }
}

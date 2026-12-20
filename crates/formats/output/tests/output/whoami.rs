// SPDX-License-Identifier: Apache-2.0
//! What `whoami` answers, against the schema that the crate writes for it.

use access::{Role, RoleInSpace, Whoami, WhoamiRole};
use serde_json::json;

use crate::schemas::complaints_at;

/// Where the crate writes the schema of what `whoami` answers.
const SCHEMA: &str = "contracts/schemas/whoami.v1.json";

/// What `whoami` answers passes its schema, and the schema refuses a space that is not a name and a role that is none.
///
/// Scenario: the answer for a listed credential for one space, and the answer for the development identity, are written as JSON and validated against `contracts/schemas/whoami.v1.json`; then the first is planted with a space in upper case, a space of 64 characters, and the role `owner`.
///
/// Expected behavior:
/// - both answers pass;
/// - each planted answer has a complaint.
#[test]
fn what_whoami_answers_passes_its_schema() {
    let listed = Whoami {
        principal: "listed:ci".to_owned(),
        spaces: vec![RoleInSpace {
            space: "team-a".parse().unwrap(),
            role: Role::Worker.into(),
        }],
        every_space: None,
    };
    let dev = Whoami {
        principal: "dev".to_owned(),
        spaces: Vec::new(),
        every_space: Some(WhoamiRole::Dev),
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

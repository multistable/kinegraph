// SPDX-License-Identifier: Apache-2.0
//! What `whoami` answers, against the schema that the crate writes for it.

use std::collections::{BTreeMap, BTreeSet};

use access::{Role, Space, Whoami};
use serde_json::json;

use crate::schemas::{complaints, complaints_at, complaints_of_at, schema_at};
use crate::space_texts::{ADMITTED, REFUSED};

/// Where the crate writes the schema of what `whoami` answers.
const SCHEMA: &str = "contracts/schemas/whoami.v1.json";

/// What `whoami` answers passes its schema, which reads past a member more, and refuses a space that is not a name and a role that is no text. Its cases are told apart by the principal, so the development identity's answer passes its own case and no other, and one that holds a role is refused. The roles are a set that no page calls closed, so a word that this build does not write where a role goes is a role that a later build adds, which a reader takes as a name (versions §2): `owner`, and `dev` where a role goes in an answer of another principal, pass.
///
/// Scenario: the answers for a listed credential for one space, for one for every space, and for the development identity, each with one space, are written as JSON and validated against `contracts/schemas/whoami.v1.json`, and the development identity's against each of its three cases alone; then each answer with one member more, and with one member more in its space's item; then they are planted with a space in upper case, a space of 64 characters, a role that is a number, and the role `admin` in the development identity's space and in its `every_space`, and the development identity's answer is taken without its `every_space`, so that only its principal tells it from a listed credential's; then with the role `owner`, the role `dev` in a listed credential's space and in its `every_space`, and the principal `listed:ci` in the development identity's answer.
///
/// Expected behavior:
/// - the three answers pass, and so does each with a member more, on the answer or on its item;
/// - the development identity's answer passes its own case alone, the third;
/// - each answer planted with a fault of form, or with a role in the development identity's answer, has a complaint, and so has the development identity's answer without its `every_space`;
/// - each answer planted with a later role, or read as one, has none.
#[test]
fn what_whoami_answers_passes_its_schema() {
    let space: Space = "team-a".parse().unwrap();
    let listed = Whoami::Spaces {
        principal: "listed:ci".to_owned(),
        roles: BTreeMap::from([(space.clone(), Role::Worker)]),
    };
    let every = Whoami::EverySpace {
        principal: "listed:watch".to_owned(),
        role: Role::Viewer,
        deployed: BTreeSet::from([space.clone()]),
    };
    let dev = Whoami::Development {
        deployed: BTreeSet::from([space]),
    };
    let [listed, every, dev] =
        [listed, every, dev].map(|answer| serde_json::to_value(answer).unwrap());

    for answer in [&listed, &every, &dev] {
        assert_eq!(complaints_at(SCHEMA, answer), Ok(Vec::new()), "{answer}");
        for at in ["", "/spaces/0"] {
            let mut more = answer.clone();
            more.pointer_mut(at).unwrap()["note"] = json!("read past");
            assert_eq!(complaints_at(SCHEMA, &more), Ok(Vec::new()), "{more}");
        }
    }
    let schema = schema_at(SCHEMA).unwrap();
    let passed: Vec<bool> = (0..3)
        .map(|index| {
            let mut case = schema["anyOf"][index].clone();
            case["$defs"] = schema["$defs"].clone();
            complaints(&case, &dev) == Ok(Vec::new())
        })
        .collect();
    assert_eq!(passed, [false, false, true]);
    let planted = [
        (&listed, "/spaces/0/space", json!("Team-A")),
        (&listed, "/spaces/0/space", json!("a".repeat(64))),
        (&listed, "/spaces/0/role", json!(1)),
        (&dev, "/spaces/0/role", json!("admin")),
        (&dev, "/every_space", json!("admin")),
    ];
    let later = [
        (&listed, "/spaces/0/role", json!("owner")),
        (&listed, "/spaces/0/role", json!("dev")),
        (&every, "/every_space", json!("dev")),
        (&dev, "/principal", json!("listed:ci")),
    ];
    let mut no_every_space = dev.clone();
    no_every_space
        .as_object_mut()
        .unwrap()
        .remove("every_space");
    for (answer, pointer, value) in planted {
        let mut planted = answer.clone();
        *planted.pointer_mut(pointer).unwrap() = value;
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
    let complaints = complaints_at(SCHEMA, &no_every_space);
    assert_ne!(complaints, Ok(Vec::new()), "{no_every_space}");
    for (answer, pointer, value) in later {
        let mut later = answer.clone();
        *later.pointer_mut(pointer).unwrap() = value;
        assert_eq!(complaints_at(SCHEMA, &later), Ok(Vec::new()), "{later}");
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

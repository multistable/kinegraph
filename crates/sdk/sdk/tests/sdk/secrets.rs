// SPDX-License-Identifier: Apache-2.0
//! A secret's value, as the library finds it in its file and puts it at its position (worker §2), and the failure of one that it does not find (errors §3.1).

use kinegraph_sdk::{Failed, Job, NotInForm, effect};
use runs::Pointer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::handed::{Folder, handed};
use crate::shop::ready;

/// What a call to the desk takes: a key, which takes a secret, and other keys in a list.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Keyed {
    /// The desk's key.
    #[schemars(transform = kinegraph_sdk::takes::secret)]
    pub(crate) key: String,
    /// Other keys, each of which may take a secret.
    #[serde(default)]
    pub(crate) others: Vec<Option<String>>,
}

/// What a call to the desk gives: how many characters each key it was given holds, and none of them.
#[derive(Serialize, JsonSchema)]
struct Counted {
    /// How many characters the key holds.
    key: usize,
    /// How many characters each other key holds, or none.
    others: Vec<Option<usize>>,
}

/// Counts the characters of each key that it is given.
async fn counts(_job: Job, config: Keyed) -> Result<Counted, Failed> {
    Ok(Counted {
        key: config.key.chars().count(),
        others: config
            .others
            .iter()
            .map(|other| other.as_ref().map(|other| other.chars().count()))
            .collect(),
    })
}

/// Returns what an attempt at the desk settles with, its configuration and reads given, and the secrets found in the folder given, or why the job is not one.
fn attempted(
    folder: Option<&Folder>,
    config: &Value,
    reads: &[(&str, Pointer)],
) -> Result<Value, NotInForm> {
    let kind = effect("shop.count@1", "Count the keys.", counts).example(
        Keyed {
            key: "k".to_owned(),
            others: Vec::new(),
        },
        Counted {
            key: 1,
            others: Vec::new(),
        },
    );
    let job = handed("shop.count@1", config, reads);
    ready(kind.attempt(&job, folder.map(Folder::path)))
        .map(|withheld| serde_json::to_value(withheld).unwrap())
}

/// Returns the pointer to the key.
fn key() -> Pointer {
    Pointer::root().key("key")
}

/// A value is the text of its file, less one closing line ending where the file holds no other line feed, and it is read at every attempt.
///
/// Scenario: the key's file holds a value and then, at each attempt, another: with `\n`, with `\r\n`, two lines ended, a byte-order mark and spaces, and no ending.
///
/// Expected behavior:
/// - the handler is given the text less one closing `\n` or `\r\n` where the file holds one line, and every character otherwise.
#[test]
fn a_value_is_its_file_text_less_one_closing_line_ending_alone() {
    let folder = Folder::new("ending");
    let config = json!({"key": null});
    let read = |bytes: &[u8]| {
        folder.holds("shop_key", bytes);
        attempted(Some(&folder), &config, &[("shop_key", key())]).unwrap()["result"]["key"].clone()
    };

    let counted = [
        &b"abcd\n"[..],
        b"abcd\r\n",
        b"ab\ncd\n",
        "\u{feff} ab ".as_bytes(),
        b"abcd",
    ]
    .map(read);

    assert_eq!(counted, [json!(4), json!(4), json!(6), json!(5), json!(4)]);
}

/// A value is found through a link, where the secret's path holds one.
///
/// Scenario: the space's folder holds the key's file as a link to a file outside the folder of secrets.
///
/// Expected behavior:
/// - the handler is given the text of the file that the link leads to.
#[cfg(unix)]
#[test]
fn a_value_is_found_through_a_link() {
    let folder = Folder::new("link");
    let outside = Folder::new("outside");
    outside.holds("real_key", b"abcdefg");
    folder.holds("placeholder", b"");
    std::os::unix::fs::symlink(
        outside.path().join("shop").join("real_key"),
        folder.path().join("shop").join("shop_key"),
    )
    .unwrap();

    let body = attempted(Some(&folder), &json!({"key": null}), &[("shop_key", key())]).unwrap();

    assert_eq!(body["result"]["key"], json!(7));
}

/// Each value is put at its position, inside lists too, and the job keeps its null.
///
/// Scenario: a configuration reads the key and the second of its other keys, each from a secret of its own.
///
/// Expected behavior:
/// - the handler is given each value at its position, and null where no secret reads;
/// - the job's own configuration still holds null at each position.
#[test]
fn each_value_is_put_at_its_position_and_the_job_keeps_its_null() {
    let folder = Folder::new("positions");
    folder
        .holds("shop_key", b"abcdef")
        .holds("other_key", b"xyz");
    let config = json!({"key": null, "others": [null, null]});
    let reads = [
        ("shop_key", key()),
        ("other_key", Pointer::root().key("others").index(1)),
    ];

    let body = attempted(Some(&folder), &config, &reads).unwrap();

    assert_eq!(body["result"], json!({"key": 6, "others": [null, 3]}));
    assert_eq!(config["others"], json!([null, null]));
}

/// A secret of which no value is found fails the attempt with `secret.not_found`, saying what was not found and no path, and runs no code.
///
/// Scenario: an attempt reads two secrets, with no folder named, a folder that does not exist, a folder with no folder of the space, one of the space with no file of the first secret, and one whose first file is not UTF-8.
///
/// Expected behavior:
/// - each settles as `secret.not_found`, not to be tried again, whose details name the first secret in the job's order and what was not found;
/// - no message holds the folder's path.
#[test]
fn a_secret_with_no_value_fails_its_attempt_with_what_was_not_found() {
    let config = json!({"key": null, "others": [null]});
    let reads = [
        ("shop_key", key()),
        ("other_key", Pointer::root().key("others").index(0)),
    ];
    let empty = Folder::new("empty");
    let unspaced = Folder::new("unspaced");
    std::fs::create_dir_all(unspaced.path().join("bank")).unwrap();
    let spaced = Folder::new("spaced");
    spaced.holds("other_key", b"abcd");
    let unreadable = Folder::new("unreadable");
    unreadable
        .holds("shop_key", b"\xff\xfe")
        .holds("other_key", b"abcd");
    let gone = empty.path().join("gone");
    let failure = |folder: Option<&std::path::Path>| {
        let job = handed("shop.count@1", &config, &reads);
        let kind = effect("shop.count@1", "Count.", counts).example(
            Keyed {
                key: "k".to_owned(),
                others: Vec::new(),
            },
            Counted {
                key: 1,
                others: Vec::new(),
            },
        );
        serde_json::to_value(ready(kind.attempt(&job, folder)).unwrap()).unwrap()["failure"].clone()
    };

    let failures = [
        None,
        Some(gone.as_path()),
        Some(unspaced.path()),
        Some(spaced.path()),
        Some(unreadable.path()),
    ]
    .map(failure);

    let said = |what: &str, why: &str| {
        json!({
            "type": "secret.not_found",
            "message": format!("No value of the secret `shop_key` is found: {why}."),
            "details": {"name": "shop_key", "what": what},
            "retryable": false
        })
    };
    assert_eq!(
        failures,
        [
            said(
                "folder",
                "nothing names a folder of secrets, or what is named is no folder to enter"
            ),
            said(
                "folder",
                "nothing names a folder of secrets, or what is named is no folder to enter"
            ),
            said(
                "space",
                "the folder of secrets holds no folder of the job's space to enter"
            ),
            said(
                "file",
                "the space's folder holds no file of its name to read"
            ),
            said("text", "its file is not UTF-8"),
        ]
    );
}

/// A read of a secret that names no position holding null is not a job, and nothing of it is filled or read.
///
/// Scenario: an attempt reads the key at positions that hold a text, are past a list's end, go through null, and name a key that is not there; the folder named holds no file at all.
///
/// Expected behavior:
/// - each is refused as not in form, which says so and names no position.
#[test]
fn a_read_that_names_no_null_position_is_a_job_not_in_form() {
    let config = json!({"key": "given", "others": [null]});
    let positions = [
        key(),
        Pointer::root().key("others").index(1),
        Pointer::root().key("others").index(0).key("deeper"),
        Pointer::root().key("absent"),
    ];

    let refused = positions.map(|at| attempted(None, &config, &[("shop_key", at)]));

    assert_eq!(
        refused,
        [
            Err(NotInForm),
            Err(NotInForm),
            Err(NotInForm),
            Err(NotInForm)
        ]
    );
    assert_eq!(
        NotInForm.to_string(),
        "a read of a secret names no position of the job's configuration that holds null"
    );
}

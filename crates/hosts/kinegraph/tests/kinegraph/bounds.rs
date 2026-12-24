// SPDX-License-Identifier: Apache-2.0
//! A refusal of `serve`'s or `migrate`'s own is one line within a refusal's bound, with its reason's exit class, whatever the caller gave: each text that the caller gave is cut, and `settings_refused` holds as many of its settings as fit, the first ones in their order, beside the count of them all (command line §4, §5, §10).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use output::ProgramRefusal;
use serde_json::Value;
use settings::Given;

use crate::lines::line;
use crate::shared::folder;

/// A refusal's bound: the most bytes that its line holds, its line feed among them (command line §10).
const BOUND: usize = 4096;

/// Runs `kinegraph <leaf> --config <config>`, with no variable, in the folder `at`, and returns its two streams and its exit.
fn ran(leaf: &str, at: &Path, config: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args([leaf, "--config", config])
        .env_clear()
        .current_dir(at)
        .output()
        .unwrap()
}

/// Returns the details of the refusal that a start gives of the settings file `config`, read from the folder `at` with no option and no variable, as the settings' own reader gives it, with every setting that does not pass.
fn whole(at: &Path, config: &str) -> Value {
    let at = at.to_path_buf();
    let given = Given {
        config: Some(Path::new(config)),
        options: &[],
        variables: &|_| None,
        folder: &|| Some(at.clone()),
    };
    let not_read = settings::read(&given).unwrap_err();
    Value::Object(ProgramRefusal::from(not_read).details())
}

/// Returns a folder of its own named `name` that holds the settings file `config` with `text`.
fn written(name: &str, config: &str, text: &str) -> PathBuf {
    let at = folder(name);
    fs::write(at.join(config), text).unwrap();
    at
}

/// Returns ten credentials that each write `hash` where `sha256` is meant: each is refused twice.
fn credentials() -> String {
    let credential = |at: u32| {
        format!(
            "[[access.credentials]]\nname = \"c{at}\"\nrole = \"viewer\"\nspace = \"*\"\nhash = \"{at:064}\"\n\n"
        )
    };
    (1..=10).map(credential).collect::<Vec<_>>().concat()
}

/// Returns forty keys that no setting has.
fn keys() -> String {
    (1..=40)
        .map(|at| format!("key{at} = 1\n"))
        .collect::<Vec<_>>()
        .concat()
}

/// Holds what `leaf` wrote of `output`, refused as `settings_refused` of the settings file `config` in the folder `at`: one line within its bound, nothing on standard error, exit 6, the count of every setting that does not pass, and at least one of them, the first ones in their order, with one more past the bound.
fn holds_the_settings_that_fit(leaf: &str, output: &Output, at: &Path, config: &str) {
    let all = whole(at, config);
    let said = line(output);
    let every = all["settings"].as_array().unwrap();
    let kept = said["details"]["settings"].as_array().unwrap();
    let bytes = output.stdout.len();
    assert!(bytes <= BOUND, "{leaf} {config}: {bytes} bytes");
    assert_eq!(
        (&said["reason"], output.status.code()),
        (&"settings_refused".into(), Some(6)),
        "{leaf} {config}"
    );
    assert_eq!(said["details"]["count"], every.len(), "{leaf} {config}");
    assert!(!kept.is_empty(), "{leaf} {config}");
    assert_eq!(kept[..], every[..kept.len()], "{leaf} {config}");
    if let Some(next) = every.get(kept.len()) {
        let next = serde_json::to_string(next).unwrap();
        assert!(
            bytes + 1 + next.len() > BOUND,
            "{leaf} {config}: {bytes} bytes"
        );
    }
}

/// Settings with twenty refusals or forty are one line of `settings_refused` within its bound, with the first that fit and the count of all, on `serve` and on `migrate`.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` naming settings of ten credentials that each write `hash` where `sha256` is meant, in a file whose name is 120 characters long, so that its line would be past its bound with every refusal; and then settings of forty keys that no setting has.
///
/// Expected behavior:
/// - each run writes one line of at most 4,096 bytes, nothing on standard error, and exits 6, `invalid_input`;
/// - the line is `settings_refused`, whose `count` is 20, then 40;
/// - its `settings` are the first of those, in their order, one at least, as many as fit: one more would make the line longer than its bound.
#[test]
fn many_settings_that_do_not_pass_are_one_line_within_its_bound() {
    let long = format!("{}.toml", "c".repeat(115));
    let inputs = [
        ("credentials", long.as_str(), 20, credentials()),
        ("keys", "settings.toml", 40, keys()),
    ];
    for (name, config, count, text) in inputs {
        let at = written(&format!("bounds-{name}"), config, &text);
        assert_eq!(whole(&at, config)["count"], count);
        for leaf in ["serve", "migrate"] {
            let output = ran(leaf, &at, config);

            holds_the_settings_that_fit(leaf, &output, &at, config);
        }
    }
}

/// A key of 3,000 characters is cut where the refusal holds it, so the refusal is one line within its bound, on `serve` and on `migrate`.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` naming settings of one key of 3,000 letters, which no setting has.
///
/// Expected behavior:
/// - each run writes one line of at most 4,096 bytes, nothing on standard error, and exits 6;
/// - the line is `settings_refused`, whose `count` is 1, and whose one setting is the key's first 128 letters and `…`, and so is the key that its change names.
#[test]
fn a_key_that_the_caller_gave_is_cut_where_its_refusal_holds_it() {
    let key = "k".repeat(3000);
    let at = written("bounds-one-key", "settings.toml", &format!("{key} = 1\n"));
    for leaf in ["serve", "migrate"] {
        let output = ran(leaf, &at, "settings.toml");

        holds_the_settings_that_fit(leaf, &output, &at, "settings.toml");
        let said = line(&output);
        assert_eq!(said["details"]["count"], 1, "{leaf}");
        let cut = format!("{}…", "k".repeat(128));
        let change = format!("Remove `{cut}`: this server reads no setting by that name.");
        assert_eq!(
            (
                &said["details"]["settings"][0]["setting"],
                &said["details"]["settings"][0]["change"]
            ),
            (&cut.into(), &change.into()),
            "{leaf}"
        );
    }
}

/// A path of 3,825 characters is cut where the refusal holds it, so the refusal of a file that is not read is one line within its bound, with its class, on `serve` and on `migrate`.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` given a path of 3,825 characters, which the system refuses as too long.
///
/// Expected behavior:
/// - each run writes one line of at most 4,096 bytes, nothing on standard error, and exits 4, `refused`;
/// - the line is `read_refused`, whose `path` is the path's first 128 characters and `…`, with what the system said, as the settings' own reader gives it.
#[test]
fn a_path_that_the_caller_gave_is_cut_where_its_refusal_holds_it() {
    let at = folder("bounds-long-path");
    let config = format!("{}a-settings.toml", "long/".repeat(762));
    assert_eq!(config.chars().count(), 3825);
    for leaf in ["serve", "migrate"] {
        let output = ran(leaf, &at, &config);

        let said = line(&output);
        let bytes = output.stdout.len();
        assert!(bytes <= BOUND, "{leaf}: {bytes} bytes");
        assert_eq!(
            (&said["reason"], output.status.code()),
            (&"read_refused".into(), Some(4)),
            "{leaf}"
        );
        assert_eq!(said["details"], whole(&at, &config), "{leaf}");
        let path = said["details"]["path"].as_str().unwrap();
        assert_eq!(path.chars().count(), 129, "{leaf}");
        assert!(path.ends_with('…'), "{leaf}");
    }
}

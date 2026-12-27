// SPDX-License-Identifier: Apache-2.0
//! A refusal of `serve`'s or `migrate`'s own is one line within a refusal's bound, with its reason's exit class, whatever the caller gave: each text that the caller gave is cut, and `settings_refused` holds its first settings, in their order, as many as fit, beside the count of them all (command line §4, §5, §10).
//!
//! `check` given many paths is one line within its bound too, its result or its refusal: `args` holds the first paths, as many as keep it within 1,024 bytes, and `…` after them, and `document_refused` its first findings, as many as fit, beside the count of them all.
//!
//! What each test gives is taken alike by macOS and by Linux: a path that is to be too long is past both systems' most, 1,024 bytes and 4,096, each count holding the NUL that ends a path, and one that is to be missing is within both; and what the system says of a file is read on the same system by the settings' own reader.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use output::{ProgramRefusal, written_bytes};
use serde_json::Value;
use settings::Given;

use crate::lines::line;
use crate::running::within;
use crate::shared::folder;

/// A refusal's bound: the most bytes that its line holds, its line feed among them (command line §10).
const BOUND: usize = 4096;

/// A result's bound: the most bytes that its line holds, its line feed among them (command line §10).
const RESULT_BOUND: usize = 8192;

/// The most bytes that `args` takes as the line writes it, where a list in it is cut (command line §10).
const ARGS_BOUND: usize = 1024;

/// Runs `kinegraph <leaf> --config <config>`, with no variable, in the folder `at`, and returns its two streams and its exit.
fn ran(leaf: &str, at: &Path, config: &str) -> Output {
    ran_with(leaf, at, config, &[])
}

/// Runs `kinegraph <leaf> --config <config>`, followed by each option of `options`, named as it is written, with its value, with no variable, in the folder `at`, and returns its two streams and its exit.
fn ran_with(leaf: &str, at: &Path, config: &str, options: &[(&str, &str)]) -> Output {
    let words = (options.iter()).flat_map(|(name, value)| [*name, *value]);
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args([leaf, "--config", config])
        .args(words)
        .env_clear()
        .current_dir(at)
        .output()
        .unwrap()
}

/// Returns the details of the refusal that a start gives of the settings file `config` and of `options`, read from the folder `at` with no variable, as the settings' own reader gives it, with every setting that does not pass.
fn whole(at: &Path, config: &str, options: &[(&str, &str)]) -> Value {
    let at = at.to_path_buf();
    let given = Given {
        config: Some(Path::new(config)),
        options,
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

/// Returns `count` keys that no setting has.
fn keys(count: u32) -> String {
    (1..=count)
        .map(|at| format!("key{at} = 1\n"))
        .collect::<Vec<_>>()
        .concat()
}

/// Holds what `leaf` wrote of `output`, refused as `settings_refused` of the settings file `config` in the folder `at` and of `options`: one line within its bound, nothing on standard error, exit 6, the count of every setting that does not pass, and the first of them, in their order, as many as fit: the next one, with its comma, would be past the bound.
fn holds_the_settings_that_fit(
    leaf: &str,
    output: &Output,
    at: &Path,
    config: &str,
    options: &[(&str, &str)],
) {
    let all = whole(at, config, options);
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
    assert_eq!(kept[..], every[..kept.len()], "{leaf} {config}");
    if let Some(next) = every.get(kept.len()) {
        let comma = usize::from(!kept.is_empty());
        assert!(
            bytes + comma + written_bytes(next).unwrap() > BOUND,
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
/// - its `settings` are the first of those, in their order, as many as fit: one more would make the line longer than its bound.
#[test]
fn many_settings_that_do_not_pass_are_one_line_within_its_bound() {
    let long = format!("{}.toml", "c".repeat(115));
    let inputs = [
        ("credentials", long.as_str(), 20, credentials()),
        ("keys", "settings.toml", 40, keys(40)),
    ];
    for (name, config, count, text) in inputs {
        let at = written(&format!("bounds-{name}"), config, &text);
        assert_eq!(whole(&at, config, &[])["count"], count);
        for leaf in ["serve", "migrate"] {
            let output = ran(leaf, &at, config);

            holds_the_settings_that_fit(leaf, &output, &at, config, &[]);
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

        holds_the_settings_that_fit(leaf, &output, &at, "settings.toml", &[]);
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

/// Holds what `leaf` wrote of `output`, refused as `reason` with `exit` for the settings file `config` in the folder `at`: one line within its bound, nothing on standard error, the details that the settings' own reader gives, whole, with what the system said, and its `path`, the file's as the program reads it from `at`, cut to its first 128 characters and `…`.
fn holds_the_cut_path(
    leaf: &str,
    output: &Output,
    at: &Path,
    config: &str,
    (reason, exit): (&str, i32),
) {
    let said = line(output);
    let bytes = output.stdout.len();
    assert!(bytes <= BOUND, "{leaf}: {bytes} bytes");
    assert_eq!(
        (&said["reason"], output.status.code()),
        (&reason.into(), Some(exit)),
        "{leaf}"
    );
    assert_eq!(said["details"], whole(at, config, &[]), "{leaf}");
    let path = said["details"]["path"].as_str().unwrap();
    assert_eq!(path.chars().count(), 129, "{leaf}");
    assert!(path.ends_with('…'), "{leaf}");
}

/// A path that the caller gave is cut where the refusal of a file that is not read holds it, so that refusal is one line within its bound, with its class, on `serve` and on `migrate`.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` given a path of 5,015 characters, past the most that macOS takes, 1,024 bytes, and the most that Linux takes, 4,096, so that each system refuses it as too long.
///
/// Expected behavior:
/// - each run writes one line of at most 4,096 bytes, nothing on standard error, and exits 4, `refused`;
/// - the line is `read_refused`, whose `path`, the file's as it is read from the folder that the program was started in, is its first 128 characters and `…`, with what the system said, as the settings' own reader gives it.
#[test]
fn a_path_too_long_for_the_system_is_cut_where_its_refusal_holds_it() {
    let at = folder("bounds-long-path");
    let config = format!("{}a-settings.toml", "long/".repeat(1000));
    assert_eq!(config.len(), 5015);
    for leaf in ["serve", "migrate"] {
        let output = ran(leaf, &at, &config);

        holds_the_cut_path(leaf, &output, &at, &config, ("read_refused", 4));
    }
}

/// A path of a file that is not there is cut where its refusal holds it, on `serve` and on `migrate`. No path that both systems take, under 1,024 bytes, passes the bound by itself, even with each character written as its escape; this holds the cut of `no_file`, the commoner case of a long path.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` given a path of 486 characters, whose folders are not there: with the folder that it is read from, well within what both systems take.
///
/// Expected behavior:
/// - each run writes one line, nothing on standard error, and exits 3, `not_found`;
/// - the line is `no_file`, whose `path`, the file's as it is read from the folder that the program was started in, is its first 128 characters and `…`, as the settings' own reader gives it.
#[test]
fn a_path_that_is_not_there_is_cut_where_its_refusal_holds_it() {
    let at = folder("bounds-missing-path");
    let config = format!("{}s.toml", "missing/".repeat(60));
    assert_eq!(config.len(), 486);
    for leaf in ["serve", "migrate"] {
        let output = ran(leaf, &at, &config);

        holds_the_cut_path(leaf, &output, &at, &config, ("no_file", 3));
    }
}

/// A refusal's line is made in a time that grows with its settings, not with their square.
///
/// Scenario: each of `serve` and `migrate` is run with `--config` naming settings of 10,000 keys that no setting has.
///
/// Expected behavior:
/// - each ends within 20 seconds, which a debug build that fits the list once takes well within;
/// - its line is as `holds_the_settings_that_fit` asks, with `count` 10,000.
#[test]
fn thousands_of_settings_are_fitted_in_one_pass() {
    let at = written("bounds-thousands", "settings.toml", &keys(10_000));
    for leaf in ["serve", "migrate"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
            .args([leaf, "--config", "settings.toml"])
            .env_clear()
            .current_dir(&at)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let ended = within(Duration::from_secs(20), || {
            child.try_wait().unwrap().is_some()
        });
        let _killed = child.kill();
        let output = child.wait_with_output().unwrap();

        assert!(ended, "{leaf} did not end within 20 seconds");
        holds_the_settings_that_fit(leaf, &output, &at, "settings.toml", &[]);
        assert_eq!(line(&output)["details"]["count"], 10_000, "{leaf}");
    }
}

/// Where the first setting does not fit, the list is empty, though a later one would fit: a list in a refusal holds its first items, so that a reader knows which it was not given, those after the last one shown (command line §10 item 4).
///
/// Scenario: in a folder that holds a settings file of one key of 200 × U+2028, under two folders whose names are 64 × U+2028 each, each of `serve` and `migrate` is run with `--config` naming it, and `--mode` and `--listen` each given 200 × U+2028. Each text is cut to 128 characters, and each U+2028 is written as six bytes, so `args` takes some 2.3 KB and the key's refusal, which names the key twice, some 1.6 KB.
///
/// Expected behavior:
/// - each run writes one line within its bound, nothing on standard error, and exits 6;
/// - the line is `settings_refused` with `count` 3, the key's, `mode`'s and `listen`'s, and no setting, as `holds_the_settings_that_fit` asks: the first does not fit.
#[test]
fn a_first_setting_that_does_not_fit_leaves_the_list_empty() {
    let (wide, name) = ("\u{2028}".repeat(200), "\u{2028}".repeat(64));
    let config = format!("{name}/{name}/settings.toml");
    let at = folder("bounds-first-too-wide");
    fs::create_dir_all(at.join(&name).join(&name)).unwrap();
    fs::write(at.join(&config), format!("\"{wide}\" = 1\n")).unwrap();
    let options = [("--mode", wide.as_str()), ("--listen", wide.as_str())];
    for leaf in ["serve", "migrate"] {
        let output = ran_with(leaf, &at, &config, &options);

        holds_the_settings_that_fit(leaf, &output, &at, &config, &options);
        let said = line(&output);
        assert_eq!(
            (&said["details"]["count"], &said["details"]["settings"]),
            (&3.into(), &Value::Array(Vec::new())),
            "{leaf}"
        );
    }
}

/// A document that the check refuses nothing in, of kinegraph's own kinds alone: a start, then a wait.
const PASSING: &str = r#"{"kinegraph":1,"name":"many","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;

/// A document with one field that no document takes, `colour`: the check gives it one finding.
const COLOURED: &str = r#"{"colour":"red","kinegraph":1,"name":"many","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;

/// Returns a folder of its own, `name`, holding eighty documents of `text`, and their names in their order, each 120 characters long.
fn documents(name: &str, text: &str) -> (PathBuf, Vec<String>) {
    let at = folder(name);
    let names: Vec<String> = (0..80)
        .map(|count| format!("{count:03}{}.workflow.json", "d".repeat(103)))
        .collect();
    for name in &names {
        fs::write(at.join(name), text).unwrap();
    }
    (at, names)
}

/// Returns the line that `kinegraph check` writes over `paths`, run in the folder `at` with no variable, where it writes one line and nothing on standard error, with how many bytes it takes and the program's exit.
fn checked(at: &Path, paths: &[String]) -> (Value, usize, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("check")
        .args(paths)
        .env_clear()
        .current_dir(at)
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert_eq!((out.lines().count(), err.as_ref()), (1, ""), "{out}");
    let line = serde_json::from_str(&out).unwrap();
    (line, output.stdout.len(), output.status.code())
}

/// `check` given eighty paths is one line within its bound, whether every document passes or each has a finding: `args` holds its first paths and `…`, and the refusal its first findings beside the count of them all.
///
/// Scenario: `check` is given eighty paths of 120 characters each, the names of the documents of the folder that it is run in, whose `args` whole would take 9,850 bytes; once where every document passes, once where each has one finding.
///
/// Expected behavior:
/// - where every document passes, the line is `ok`, of at most 8,192 bytes, with `documents` 80, and exits 0;
/// - where each has a finding, the line is `document_refused`, of at most 4,096 bytes, with `count` 80 and at least one finding, and exits 6;
/// - in each, `args` takes at most 1,024 bytes as the line writes it, and its `path` holds the first eight paths and `…`.
#[test]
fn many_paths_given_to_check_are_one_line_within_its_bound() {
    let (passing, names) = documents("bounds-check-passing", PASSING);
    let (coloured, _) = documents("bounds-check-coloured", COLOURED);
    let mut kept: Vec<Value> = names[..8]
        .iter()
        .map(|name| Value::from(name.as_str()))
        .collect();
    kept.push(Value::from("…"));

    let (ok, ok_bytes, ok_exit) = checked(&passing, &names);
    let (refused, refused_bytes, refused_exit) = checked(&coloured, &names);

    assert!(ok_bytes <= RESULT_BOUND, "{ok_bytes} bytes");
    assert_eq!(
        (&ok["result"]["documents"], ok_exit),
        (&Value::from(80), Some(0))
    );
    assert!(refused_bytes <= BOUND, "{refused_bytes} bytes");
    assert_eq!(
        (
            &refused["error"]["reason"],
            &refused["error"]["details"]["count"],
            refused_exit
        ),
        (&Value::from("document_refused"), &Value::from(80), Some(6))
    );
    assert_ne!(
        refused["error"]["details"]["findings"],
        Value::Array(Vec::new())
    );
    for line in [&ok, &refused] {
        assert!(
            written_bytes(&line["args"]).unwrap() <= ARGS_BOUND,
            "{line}"
        );
        assert_eq!(line["args"]["path"], Value::Array(kept.clone()));
    }
}
